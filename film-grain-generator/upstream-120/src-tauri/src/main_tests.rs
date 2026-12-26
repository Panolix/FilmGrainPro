use super::*;
use base64::{engine::general_purpose, Engine as _};
use image::ImageFormat;
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::future::Future;
use std::io::Cursor;
use std::path::Path;
use std::task::{Context, Poll, Waker};

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let waker = Waker::noop();
    let mut context = Context::from_waker(waker);
    match future.as_mut().poll(&mut context) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("test future unexpectedly yielded"),
    }
}

fn model(metric: &str, value: f64, scale: &str) -> GrainModel {
    GrainModel {
        iso: Some(400),
        film_type: Some("bw_neg".to_string()),
        graininess: Some(GraininessMetric {
            metric: Some(metric.to_string()),
            value: Some(value),
            scale: Some(scale.to_string()),
            ..GraininessMetric::default()
        }),
        morphology: Some(GrainMorphology {
            family: Some("tabular".to_string()),
        }),
        grain_size_um: Some(GrainSizeModel {
            min: 0.4,
            mean: 0.9,
            max: 2.0,
            sigma: Some(0.35),
        }),
        push: None,
        ei_range: None,
        halation: None,
        development_series: None,
    }
}

fn morph(family: &str) -> GrainModel {
    GrainModel {
        iso: None,
        film_type: None,
        graininess: None,
        morphology: Some(GrainMorphology {
            family: Some(family.to_string()),
        }),
        grain_size_um: None,
        push: None,
        ei_range: None,
        halation: None,
        development_series: None,
    }
}

fn params() -> GrainParams {
    GrainParams {
        seed: 42,
        film_stock: String::new(),
        exposure_compensation: 0.0,
        size_multiplier: 1.0,
        contrast: 100.0,
        grain_density: 1000,
        width: 256,
        height: 256,
        film_age_years: Some(0.0),
        storage_temp: Some(20.0),
    }
}

#[test]
fn locked_overlay_seed_repeats_colour_and_halation() {
    let mut p = params();
    p.film_stock = "CineStill 800T".into();
    let state = AppState::default();
    let run = |p: &GrainParams| {
        generate_grain_blocking(&state, p, state.begin_generation(), &|| false)
            .unwrap()
            .data
    };
    let a = run(&p);
    assert!(a == run(&p));
    p.seed += 1;
    assert!(a != run(&p));
}

#[test]
fn pgi_normalises_to_unit_range_including_ektar_24() {
    assert!((grain_index(Some(&model("pgi", 48.0, "kodak_pgi")), 800) - 1.0).abs() < 1e-6);
    assert!(grain_index(Some(&model("pgi", 24.0, "kodak_pgi")), 100).abs() < 1e-6);
    let mid = grain_index(Some(&model("pgi", 36.0, "kodak_pgi")), 800);
    assert!((mid - 0.5).abs() < 0.01, "got {}", mid);
}

#[test]
fn bw_rms_normalises_and_tri_x_is_high() {
    assert!(grain_index(Some(&model("rms_diffuse", 6.0, "kodak_bw_rms_48um")), 100).abs() < 1e-6);
    assert!(
        (grain_index(Some(&model("rms_diffuse", 22.0, "kodak_bw_rms_48um")), 400) - 1.0).abs()
            < 1e-6
    );
    let tri = grain_index(Some(&model("rms_diffuse", 17.0, "kodak_bw_rms_48um")), 400);
    assert!(tri > 0.6 && tri < 0.75, "Tri-X index was {}", tri);
}

#[test]
fn motion_picture_negative_scale_and_cross_class_ordering() {
    let mp = |value: f64| {
        grain_index(
            Some(&model("rms_diffuse", value, "kodak_mp_neg_rms_48um")),
            800,
        )
    };
    assert!((mp(4.0) - 0.0).abs() < 1e-6);
    assert!((mp(6.25) - 0.5).abs() < 1e-6);
    assert!((mp(8.5) - 1.0).abs() < 1e-6);
    assert!(mp(4.36) < mp(5.97) && mp(5.97) < mp(7.03));

    let stocks = load_film_stock_data().expect("fixed.json should parse");
    let models = grain_models().expect("grain_model.json should parse");
    let mean_opacity = |name: &str| {
        let p = params();
        let grains = generate_grains_advanced(&stocks[name], &p, None, models.get(name))
            .expect("generation should succeed");
        grains.iter().map(|g| g.opacity).sum::<f32>() / grains.len() as f32
    };
    let cs800 = mean_opacity("CineStill 800T");
    let velvia = mean_opacity("Fuji Velvia 50");
    let c200 = mean_opacity("Fuji C200");
    let portra800 = mean_opacity("Kodak Portra 800");
    let cs50 = mean_opacity("CineStill 50D");
    let ektar = mean_opacity("Kodak Ektar 100");
    assert!(
        cs800 > velvia,
        "CineStill 800T {:.3} should exceed Velvia 50 {:.3}",
        cs800,
        velvia
    );
    assert!(
        cs800 > c200,
        "CineStill 800T {:.3} should exceed Fuji C200 {:.3}",
        cs800,
        c200
    );
    assert!(
        portra800 > cs800,
        "Portra 800 {:.3} should exceed CineStill 800T {:.3}",
        portra800,
        cs800
    );
    assert!(
        cs50 > ektar,
        "CineStill 50D {:.3} should exceed Ektar 100 {:.3}",
        cs50,
        ektar
    );
    assert_eq!(
        models["Kodak Vision3 500T"]
            .graininess
            .as_ref()
            .unwrap()
            .scale
            .as_deref(),
        Some("kodak_mp_neg_rms_48um")
    );
    assert_eq!(
        models["CineStill 50D"]
            .graininess
            .as_ref()
            .unwrap()
            .scale
            .as_deref(),
        Some("kodak_mp_neg_rms_48um")
    );
}

#[test]
fn colour_negative_rms_scales_do_not_clip_verified_upper_values() {
    let models = grain_models().unwrap();
    let index = |name: &str| grain_index(Some(&models[name]), 400);
    assert!(index("Agfachrome CTprecisa 200") < index("Fujichrome Provia 400F"));
    assert!(index("Fujicolor Superia X-TRA 800") < index("Agfa Aviphot Color X100 PE1"));
    assert!(index("Agfa Aviphot Color X100 PE1") < index("Fuji Natura 1600"));
    let model_for = |scale: &str, value: f64| model("rms_diffuse", value, scale);
    assert!((grain_index(Some(&model_for("fuji_colneg_rms_48um", 7.0)), 1600) - 1.0).abs() < 1e-6);
    assert!((grain_index(Some(&model_for("agfa_colneg_rms_48um", 6.0)), 100) - 0.75).abs() < 1e-6);
    assert!(
        grain_index(Some(&model_for("fuji_colneg_rms_48um", 5.0)), 800)
            < grain_index(Some(&model_for("fuji_colneg_rms_48um", 7.0)), 1600)
    );
}

#[test]
fn falls_back_to_iso_when_not_published() {
    assert_eq!(grain_index(None, 50), 0.0);
    assert_eq!(grain_index(None, 3200), 1.0);
    assert!(grain_index(None, 800) > grain_index(None, 100));
}

#[test]
fn morphology_maps_to_renderer_shape_keys() {
    assert_eq!(
        morphology_shape_key(Some(&morph("tabular")), "x"),
        "tabular"
    );
    assert_eq!(
        morphology_shape_key(Some(&morph("core_shell")), "x"),
        "tabular"
    );
    assert_eq!(
        morphology_shape_key(Some(&morph("sigma")), "x"),
        "Sigma grain"
    );
    assert_eq!(
        morphology_shape_key(Some(&morph("cubic")), "x"),
        "irregular"
    );
    assert_eq!(morphology_shape_key(None, "custom"), "custom");
    assert_eq!(morphology_shape_key(None, "T-grain"), "tabular");
    assert_eq!(morphology_shape_key(None, "core-shell"), "tabular");
}

#[test]
fn grain_model_file_covers_all_dropdown_films_and_metadata() {
    let stocks = load_film_stock_data().expect("fixed.json should parse");
    let models = grain_models().expect("grain_model.json should parse");
    assert_eq!(stocks.len(), 57, "expected 57 film stocks");
    assert_eq!(models.len(), 57, "expected 57 grain models");
    for (name, stock) in &stocks {
        let model = models
            .get(name)
            .unwrap_or_else(|| panic!("grain_model.json missing {}", name));
        assert_eq!(
            stock.basic_info.iso,
            model.iso.unwrap(),
            "ISO mismatch for {}",
            name
        );
        let expected_type = match model.film_type.as_deref().unwrap() {
            "bw_neg" => "bw",
            "color_neg" | "color_rev" => "color",
            other => panic!("unexpected type {other}"),
        };
        assert_eq!(
            stock.basic_info.film_type, expected_type,
            "type mismatch for {}",
            name
        );
        assert_eq!(
            stock.basic_info.emulsion_type,
            model.film_type.clone().unwrap()
        );
        assert!(!stock.grain_structure.cluster_size.is_empty());
        assert!(!stock.grain_structure.shape.is_empty());
    }
    assert_eq!(stocks["Kodak Vision3 250D"].basic_info.iso, 250);
    assert_eq!(stocks["Ilford FP4 Plus"].basic_info.iso, 125);
    assert_eq!(stocks["Fuji Acros 100"].basic_info.emulsion_type, "bw_neg");
    assert_eq!(
        stocks["CineStill 800T"].basic_info.emulsion_type,
        "color_neg"
    );
}

#[test]
fn fixed_json_metadata_matches_grain_model() {
    let fixed = fixed_json().expect("fixed.json");
    let models = grain_models().expect("grain_model.json");
    let shape_map = [
        ("tabular", "tabular"),
        ("core_shell", "tabular"),
        ("sigma", "Sigma grain"),
        ("cubic", "irregular"),
    ];
    for (name, model) in models {
        let fx = &fixed[name];
        let family = model
            .morphology
            .as_ref()
            .unwrap()
            .family
            .as_deref()
            .unwrap();
        let expected_shape = shape_map
            .iter()
            .find(|(key, _)| *key == family)
            .map(|(_, value)| *value)
            .unwrap();
        assert_eq!(
            fx["grain_characteristics"]["shape"], expected_shape,
            "shape {}",
            name
        );
        assert_ne!(
            fx["density_distribution"]["cluster_size"],
            serde_json::Value::Null,
            "cluster {}",
            name
        );
        let hal = fx["technical_specs"]["halation"].as_str().unwrap_or("");
        assert!(
            !hal.starts_with("moderate"),
            "stale halation text for {}",
            name
        );
        let processing = fx["film_info"]["processing"].as_array().unwrap();
        let expected_base = match model.film_type.as_deref().unwrap() {
            "bw_neg" => "B&W",
            "color_neg" => "C-41",
            _ => "E-6",
        };
        assert_eq!(processing[0], expected_base, "processing base {}", name);
        if model.push.is_some() || model.ei_range.is_some() {
            assert!(processing.len() >= 2, "push text missing {}", name);
        }
    }
}

#[test]
fn get_film_info_labels_motion_picture_scale_correctly() {
    let info = block_on(upstream_get_film_info("Kodak Vision3 500T".to_string())).expect("film info");
    assert!(info
        .measured_curves
        .unwrap()
        .contains("6.19 / 7.03 / 19.07"));
    let graininess = info.graininess.expect("graininess");
    assert!(
        graininess.contains("Kodak motion-picture colour negative"),
        "{}",
        graininess
    );
    assert!(!graininess.contains("reversal film"), "{}", graininess);
    let compatible = block_on(upstream_get_film_info("Kodak Tri-X 400".to_string())).expect("film info");
    assert_eq!(compatible.iso, Some(400));
    let info = block_on(upstream_get_film_info("CineStill 400D".to_string())).expect("film info");
    let curves = info.measured_curves.unwrap();
    assert!(curves.contains("Proxy for C-41") && curves.contains("250D"));
    assert!(
        info.push_range.is_some(),
        "CineStill 400D should expose its sourced push range"
    );
}

#[test]
fn film_info_exposes_pass_uncertainty_and_fuji_corroboration() {
    for (name, spread) in [
        (
            "Ilford HP5 Plus",
            "single-pass roll spread at D≈1.0: σ_D 0.1119–0.1236 (3 rolls",
        ),
        (
            "CineStill BwXX",
            "single-pass roll spread at D≈1.0: σ_D 0.0872–0.1351 (4 rolls",
        ),
    ] {
        let info = block_on(upstream_get_film_info(name.into())).unwrap();
        let profile = info.measured_profile.expect("measured profile");
        assert!(profile.contains(spread), "{name}: {profile}");
        assert!(
            profile.contains("three-pass registration blur σ_x 2.7 / σ_y 3.2 µm"),
            "{name}: {profile}"
        );
        assert!(profile.contains("not used"), "{name}: {profile}");
    }
    let hp5_profile = block_on(upstream_get_film_info("Ilford HP5 Plus".into()))
        .unwrap()
        .measured_profile
        .expect("HP5 measured profile");
    assert!(
        hp5_profile.contains("Scanner noise exceeds 50% of total sigma_D from D = 2.45")
            && hp5_profile.contains("trustworthy to about D = 2.3"),
        "{hp5_profile}"
    );
    let velvia = block_on(upstream_get_film_info("Fuji Velvia 50".into())).unwrap();
    assert!(velvia
        .graininess
        .unwrap()
        .contains("confirmed by Fujifilm Professional Data Guide AF3-207U"));
    for name in ["Fuji Sensia 400", "Fuji Astia 100F", "Fuji Superia 1600"] {
        let info = block_on(upstream_get_film_info(name.into())).unwrap();
        assert!(info.graininess.unwrap().starts_with("RMS "), "{name}");
    }
}

#[test]
fn categorized_film_stocks_are_sorted_by_emulsion_class() {
    let categorized = block_on(upstream_get_categorized_film_stocks()).expect("categories");
    let keys: Vec<&str> = categorized.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        vec![
            "Black & White Films",
            "Color Negative Films",
            "Color Slide Films"
        ]
    );
    assert!(categorized["Color Slide Films"]["Fujifilm"].contains(&"Fuji Velvia 50".to_string()));
    assert!(!categorized["Color Negative Films"]
        .values()
        .flatten()
        .any(|n| n.contains("Velvia")));
    let negatives: Vec<&String> = categorized["Color Negative Films"]
        .values()
        .flatten()
        .collect();
    assert!(negatives.iter().any(|n| n.as_str() == "CineStill 400D"));
    assert!(negatives.iter().any(|n| n.as_str() == "Kodak Vision3 500T"));
    assert!(negatives.iter().any(|n| n.as_str() == "Fuji Superia 1600"));
    assert!(!negatives
        .iter()
        .any(|n| n.as_str() == "Kodak Ektachrome E200"));
    assert!(
        categorized["Color Slide Films"]["Kodak"].contains(&"Kodak Ektachrome E200".to_string())
    );
    assert!(categorized["Color Slide Films"]["Fujifilm"].contains(&"Fuji Sensia 400".to_string()));
}

#[test]
fn measured_graininess_drives_grain_amplitude() {
    let stocks = load_film_stock_data().expect("fixed.json should parse");
    let models = grain_models().expect("grain_model.json should parse");
    let params = params();
    let mean_opacity = |name: &str| {
        let stock = &stocks[name];
        let grains = generate_grains_advanced(stock, &params, None, models.get(name))
            .expect("generation should succeed");
        grains.iter().map(|g| g.opacity).sum::<f32>() / grains.len() as f32
    };
    let tri_x = mean_opacity("Kodak Tri-X 400");
    let pan_f = mean_opacity("Ilford Pan F Plus 50");
    assert!(
        tri_x > pan_f,
        "Tri-X {:.3} should exceed Pan F {:.3}",
        tri_x,
        pan_f
    );
}

#[test]
fn finer_grain_yields_more_grains() {
    let stocks = load_film_stock_data().expect("fixed.json should parse");
    let models = grain_models().expect("grain_model.json should parse");
    let p = params();
    let count = |name: &str| {
        generate_grains_advanced(&stocks[name], &p, None, models.get(name))
            .unwrap()
            .len()
    };
    assert!(
        count("Ilford Pan F Plus 50") > count("Ilford Delta 3200"),
        "fine grain should need more grains"
    );
}

#[test]
fn cluster_size_is_parsed_safely_from_json() {
    let stocks = load_film_stock_data().expect("fixed.json should parse");
    assert_eq!(
        stocks["Kodak Tri-X 400"].grain_structure.cluster_size,
        "2-4_grains"
    );
    assert_eq!(parse_json_cluster_size_range("2-4_grains"), (2, 4));
    assert_eq!(parse_json_cluster_size_range("3-5_grains"), (3, 5));
    assert_eq!(parse_json_cluster_size_range("single_grains"), (1, 1));
    assert_eq!(parse_json_cluster_size_range("2_4-6_grains"), (4, 6));
    assert_eq!(parse_json_cluster_size_range("heavy"), (3, 5));
    assert_eq!(parse_json_cluster_size_range(""), (2, 3));
    assert_eq!(parse_json_cluster_size_range("0-0"), (2, 3));
    assert_eq!(
        parse_json_cluster_size_range(&stocks["Kodak Tri-X 400"].grain_structure.cluster_size),
        (2, 4)
    );
}

#[test]
fn halation_uses_sourced_intensity_and_skips_non_halating_films() {
    let stocks = load_film_stock_data().expect("fixed.json should parse");
    let models = grain_models().expect("grain_model.json should parse");
    let p = params();
    let base = generate_grains_advanced(
        &stocks["CineStill 800T"],
        &p,
        variation_data().unwrap().get("CineStill 800T"),
        models.get("CineStill 800T"),
    )
    .unwrap();
    let strong_model = models.get("CineStill 800T").unwrap().clone();
    let mut soft_model = strong_model.clone();
    soft_model.halation.as_mut().unwrap().intensity = Some("soft".to_string());
    let mut strong = base.clone();
    apply_halation_effect(&mut strong, Some(&strong_model), &p);
    let strong_hal: Vec<&Grain> = strong.iter().filter(|g| g.halation).collect();
    let mut soft = base.clone();
    apply_halation_effect(&mut soft, Some(&soft_model), &p);
    let soft_hal: Vec<&Grain> = soft.iter().filter(|g| g.halation).collect();
    assert!(!strong_hal.is_empty() && !soft_hal.is_empty());
    assert!(
        strong_hal.len() > soft_hal.len(),
        "strong halation ({}) should add more grains than soft ({})",
        strong_hal.len(),
        soft_hal.len()
    );
    let mean_op = |g: &[&Grain]| g.iter().map(|x| x.opacity).sum::<f32>() / g.len() as f32;
    assert!(mean_op(&strong_hal) > mean_op(&soft_hal));

    let mut plain = generate_grains_advanced(
        &stocks["Kodak Ektar 100"],
        &p,
        variation_data().unwrap().get("Kodak Ektar 100"),
        models.get("Kodak Ektar 100"),
    )
    .unwrap();
    let before = plain.len();
    apply_halation_effect(&mut plain, models.get("Kodak Ektar 100"), &p);
    assert_eq!(plain.len(), before, "Ektar must not gain halation grains");
    assert_eq!(
        models["CineStill 50D"]
            .halation
            .as_ref()
            .unwrap()
            .intensity
            .as_deref(),
        Some("soft")
    );
    assert_eq!(
        models["CineStill 800T"]
            .halation
            .as_ref()
            .unwrap()
            .intensity
            .as_deref(),
        Some("strong")
    );
}

#[test]
fn emulsion_class_orders_grain_visibility() {
    let mk = |t: &str| GrainModel {
        iso: None,
        film_type: Some(t.to_string()),
        graininess: None,
        morphology: None,
        grain_size_um: None,
        push: None,
        ei_range: None,
        halation: None,
        development_series: None,
    };
    assert!(class_weight(Some(&mk("bw_neg"))) > class_weight(Some(&mk("color_neg"))));
    assert!(class_weight(Some(&mk("color_neg"))) > class_weight(Some(&mk("color_rev"))));
    assert_eq!(class_weight(None), 1.0);
}

#[test]
fn push_latitude_uses_datasheet_data_including_pull_only_panf() {
    let models = grain_models().expect("grain_model.json should parse");
    let tri = push_latitude_stops(models.get("Kodak Tri-X 400"));
    assert!((tri - 3.0).abs() < 0.01, "Tri-X latitude was {}", tri);
    let vel = push_latitude_stops(models.get("Fuji Velvia 50"));
    assert!((vel - 1.0).abs() < 0.01, "Velvia latitude was {}", vel);
    let p800 = push_latitude_stops(models.get("Kodak Portra 800"));
    assert!(
        (p800 - 2.0).abs() < 0.01,
        "Portra 800 latitude was {}",
        p800
    );
    assert!(push_latitude_stops(models.get("Kodak Ektar 100")) >= 1.0);
    assert_eq!(push_latitude_stops(models.get("Ilford Pan F Plus 50")), 0.0);
    assert_eq!(push_latitude_stops(models.get("Fuji Neopan 400")), 3.0);
    assert_eq!(push_latitude_stops(models.get("Fuji Neopan 1600")), 1.0);
    let panf_boost = push_response(models.get("Ilford Pan F Plus 50"), 2.0).1;
    let trix_boost = push_response(models.get("Kodak Tri-X 400"), 2.0).1;
    assert!(
        panf_boost < trix_boost,
        "Pan F {panf_boost} should respond less than Tri-X {trix_boost}"
    );
    assert!((push_latitude_stops(models.get("CineStill 400D")) - 3.0).abs() < 0.01);
}

#[test]
fn push_raises_grain_more_on_high_latitude_films() {
    let models = grain_models().expect("grain_model.json should parse");
    let op = |name: &str, stops: f32| push_response(models.get(name), stops).1;
    assert!(op("Kodak Tri-X 400", 3.0) > op("Fuji Velvia 50", 3.0));
    assert!((op("Kodak Tri-X 400", 0.0) - 1.0).abs() < 1e-6);
    assert!(op("Kodak Tri-X 400", -2.0) < 1.0);
}

#[test]
fn params_validation_rejects_unsafe_inputs() {
    let valid = params();
    assert!(valid.validate().is_ok());
    let mut bad = valid.clone();
    bad.width = 8;
    assert!(bad.validate().is_err());
    let mut bad = valid.clone();
    bad.width = 4096;
    bad.height = 2160;
    assert!(bad.validate().is_ok());
    bad.height = 4096;
    assert!(bad.validate().is_err());
    let mut bad = valid.clone();
    bad.grain_density = 10;
    assert!(bad.validate().is_err());
    let mut bad = valid.clone();
    bad.grain_density = 1_000_000;
    assert!(bad.validate().is_err());
    let mut bad = valid.clone();
    bad.contrast = f32::NAN;
    assert!(bad.validate().is_err());
    let mut bad = valid.clone();
    bad.size_multiplier = 0.0;
    assert!(bad.validate().is_err());
    let mut bad = valid.clone();
    bad.exposure_compensation = 3.0;
    assert!(bad.validate().is_err());
    let mut bad = valid.clone();
    bad.film_age_years = Some(11.0);
    assert!(bad.validate().is_err());
    let mut bad = valid;
    bad.storage_temp = Some(99.0);
    assert!(bad.validate().is_err());
}

#[test]
fn aging_fog_grows_monotonically_and_saturates() {
    let f = |age: f32| compute_aging_effects(age, 20.0, "bw_neg").fog_density;
    assert_eq!(f(0.0), 0.0, "fresh film has no fog");
    assert!(f(1.0) > 0.0);
    assert!(f(5.0) > f(1.0));
    assert!(f(20.0) > f(5.0));
    let extreme = compute_aging_effects(200.0, 20.0, "bw_neg");
    assert!(extreme.fog_density <= 0.35 + 1e-4);
    assert!(extreme.grain_boost < 1.3, "grain boost stays a minor term");
}

#[test]
fn cold_storage_slows_fog_per_q10() {
    let fog_at = |temp: f32| compute_aging_effects(10.0, temp, "color").fog_density;
    let freezer = fog_at(-18.0);
    let fridge = fog_at(4.0);
    let room = fog_at(20.0);
    let hot = fog_at(30.0);
    assert!(freezer < fridge && fridge < room && room < hot);
    assert!(
        fridge < room * 0.5,
        "fridge storage should halve fog growth"
    );
    assert!(
        freezer < room * 0.15,
        "freezer storage should suppress fog ~10x vs room"
    );
}

#[test]
fn colour_film_fogs_faster_and_warmer_than_bw() {
    let color = compute_aging_effects(10.0, 20.0, "color");
    let bw = compute_aging_effects(10.0, 20.0, "bw");
    assert!(color.fog_density > bw.fog_density);
    assert!(color.warm_shift > 0.0, "colour film drifts warm with age");
    assert_eq!(bw.warm_shift, 0.0, "B&W fog stays neutral");
}

#[test]
fn film_tint_is_deterministic_across_threads_and_varies_per_grain() {
    let stocks = load_film_stock_data().expect("fixed.json should parse");
    let stock = stocks["Kodak Portra 400"].clone();
    let expected = film_base_grain_color(&stock).unwrap();
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let stock = stock.clone();
            std::thread::spawn(move || film_base_grain_color(&stock).unwrap())
        })
        .collect();
    for handle in handles {
        assert_eq!(handle.join().unwrap(), expected);
    }
    let mut colors = std::collections::HashSet::new();
    for seed in 0..32u64 {
        let mut rng = StdRng::seed_from_u64(seed);
        colors.insert(grain_color(&stock, &mut rng).unwrap());
    }
    assert!(
        colors.len() > 1,
        "per-grain colour variation should not be cached"
    );
    let mut rng_a = StdRng::seed_from_u64(7);
    let mut rng_b = StdRng::seed_from_u64(7);
    assert_eq!(
        grain_color(&stock, &mut rng_a).unwrap(),
        grain_color(&stock, &mut rng_b).unwrap()
    );
}

#[test]
fn neutral_bw_grain_is_monochrome_while_colour_stocks_vary() {
    let stocks = load_film_stock_data().expect("fixed.json should parse");
    for name in ["Kodak Tri-X 400", "Ilford HP5 Plus"] {
        let stock = &stocks[name];
        let mut levels = std::collections::HashSet::new();
        for seed in 0..64u64 {
            let mut rng = StdRng::seed_from_u64(seed);
            let (r, g, b) = grain_color(stock, &mut rng).unwrap();
            assert_eq!(r, g, "{} neutral R/G mismatch", name);
            assert_eq!(g, b, "{} neutral G/B mismatch", name);
            levels.insert(r);
        }
        assert!(levels.len() > 1, "{} should still vary grain density", name);
    }
    let color = &stocks["Kodak Portra 400"];
    let mut non_gray = false;
    for seed in 0..64u64 {
        let mut rng = StdRng::seed_from_u64(seed);
        let (r, g, b) = grain_color(color, &mut rng).unwrap();
        if r != g || g != b {
            non_gray = true;
            break;
        }
    }
    assert!(non_gray, "colour stock variation should remain per-channel");
}

#[test]
fn coverage_distinguishes_scan_profiles_curves_and_proxies() {
    for name in grain_models().unwrap().keys() {
        let info = block_on(upstream_get_film_info(name.clone())).unwrap();
        let fields: HashMap<_, _> = info.coverage.into_iter().collect();
        assert!(fields.contains_key("Texture") && fields.contains_key("Development"));
        assert_eq!(
            fields["Texture"].contains("Measured"),
            matches!(name.as_str(), "Ilford HP5 Plus" | "CineStill BwXX")
        );
        assert_eq!(
            fields["Tone"].contains("PGI"),
            info.graininess
                .is_some_and(|s| s.contains("Print Grain Index"))
        );
        assert_eq!(
            fields["Tone"].contains("proxy"),
            name.starts_with("CineStill") && name != "CineStill BwXX"
        );
    }
}

#[test]
fn film_info_explains_developer_study_defaults_and_overrides() {
    for name in [
        "Ilford Delta 100",
        "Ilford Delta 400",
        "Ilford Pan F Plus 50",
    ] {
        let info = block_on(upstream_get_film_info(name.into())).unwrap();
        let study = info.developer_study.expect("study fit summary");
        assert!(
            study.contains("48 µm equivalent RMS at D=1 (assumed gross)"),
            "{name}: {study}"
        );
        assert!(
            study.contains("D-76 is the default Film Simulation RMS baseline"),
            "{name}: {study}"
        );
        assert!(
            study.contains("push/pull and tone response remain modelled"),
            "{name}: {study}"
        );
        let coverage: HashMap<_, _> = info.coverage.into_iter().collect();
        assert!(coverage["Development"]
            .contains("D-76 microscope fit anchors default Film Simulation RMS"));
        // The catalogue's own estimated granularity label remains visible.
        assert!(info.graininess.unwrap().contains("[estimated]"));
        assert!(info
            .data_quality
            .contains("Graininess: class/literature estimate"));
    }
    for name in ["Kodak Tri-X 400", "Kodak T-Max 100", "Kodak T-Max 400"] {
        let info = block_on(upstream_get_film_info(name.into())).unwrap();
        let study = info.developer_study.expect("study fit summary");
        assert!(
            study.contains("Optional references at development 0 only"),
            "{name}: {study}"
        );
        assert!(
            !study.contains("default Film Simulation RMS baseline"),
            "{name}: {study}"
        );
    }
    for name in ["Fuji Neopan 400", "Ilford Delta 3200", "Kodak Portra 400"] {
        let info = block_on(upstream_get_film_info(name.into())).unwrap();
        assert!(info.developer_study.is_none(), "{name}");
    }
}

#[test]
fn grain_provenance_labels_respect_measurement_basis() {
    let grain = grain_json().expect("grain_data.json should parse");
    let films = grain["films"].as_object().expect("films");
    let tri_x = fmt_graininess(&films["Kodak Tri-X 400"]["graininess"]).unwrap();
    assert!(tri_x.contains("net"), "{}", tri_x);
    let e100 = fmt_graininess(&films["Kodak Ektachrome E100"]["graininess"]).unwrap();
    assert!(e100.contains("gross"), "{}", e100);
    let hp5 = fmt_graininess(&films["Ilford HP5 Plus"]["graininess"]).unwrap();
    assert!(hp5.contains("D-96"), "{}", hp5);
    assert!(!hp5.contains("aperture") && !hp5.contains("D=1"), "{}", hp5);
    let portra = fmt_graininess(&films["Kodak Portra 400"]["graininess"]).unwrap();
    assert!(portra.contains("8×10: 59 · 16×20: 89"));
    let ektar = fmt_graininess(&films["Kodak Ektar 100"]["graininess"]).unwrap();
    assert!(ektar.contains("Index <25") && !ektar.contains("Index 24"));
    assert!(portra.contains("print metric"), "{}", portra);
    assert!(
        !portra.contains("48 um") && !portra.contains("D=1"),
        "{}",
        portra
    );
    let quality = fmt_quality(Some(&films["Ilford HP5 Plus"]));
    assert!(
        quality.contains("grain size: class/literature estimate"),
        "{}",
        quality
    );
    assert!(quality.contains("clustering: unverified"), "{}", quality);
}

#[test]
fn ipc_grain_payload_roundtrip() {
    let frame = GeneratedFrame {
        data: vec![10, 20, 30, 255],
        width: 1,
        height: 1,
        generation_time_ms: 42,
        grain_count: 7,
        film_stock: String::new(),
    };
    let payload = grain_payload(9, &frame);
    assert_eq!(payload.len(), GRAIN_HEADER_LEN + 4);
    let (width, height, time, count, frame_id) = decode_grain_header(&payload).unwrap();
    assert_eq!((width, height, time, count, frame_id), (1, 1, 42, 7, 9));
    assert_eq!(&payload[GRAIN_HEADER_LEN..], &frame.data[..]);
    let mut bad = payload.clone();
    bad[0] ^= 0xff;
    assert!(decode_grain_header(&bad).is_err());
    assert!(decode_grain_header(&payload[..8]).is_err());
}

#[test]
fn frame_store_keeps_recent_frames_and_rejects_unknown_ids() {
    let state = AppState::default();
    let mut ids = Vec::new();
    for index in 0..(MAX_STORED_FRAMES + 2) {
        let frame = GeneratedFrame {
            data: vec![0; 4],
            width: 1,
            height: 1,
            generation_time_ms: index as u64,
            grain_count: index,
            film_stock: String::new(),
        };
        ids.push(state.store_frame(frame));
    }
    assert!(state.get_frame(ids[0]).is_err());
    assert!(state.get_frame(ids[1]).is_err());
    assert_eq!(
        state
            .get_frame(*ids.last().unwrap())
            .unwrap()
            .generation_time_ms,
        (MAX_STORED_FRAMES + 1) as u64
    );
    assert!(state.get_frame(999_999).is_err());
    let first = state.begin_generation();
    assert!(state.is_current(first));
    let second = state.begin_generation();
    assert!(!state.is_current(first));
    assert!(state.is_current(second));
}

#[test]
fn superseded_generation_is_cancelled() {
    let stocks = load_film_stock_data().expect("fixed.json should parse");
    let models = grain_models().expect("grain_model.json should parse");
    let state = AppState::default();
    let old = state.begin_generation();
    let _new = state.begin_generation();
    let mut p = params();
    p.film_stock = "Kodak Tri-X 400".to_string();
    let stock = &stocks["Kodak Tri-X 400"];
    let cancel = || !state.is_current(old);
    let result = generate_grains_advanced_cancellable(
        stock,
        &p,
        variation_data().unwrap().get("Kodak Tri-X 400"),
        models.get("Kodak Tri-X 400"),
        &cancel,
    );
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("superseded"));
}

#[test]
fn full_generation_blocking_pipeline() {
    let state = AppState::default();
    let generation_id = state.begin_generation();
    let mut p = params();
    p.film_stock = "CineStill 800T".to_string();
    let frame = generate_grain_blocking(&state, &p, generation_id, &|| false).unwrap();
    assert_eq!(frame.width, 256);
    assert_eq!(frame.height, 256);
    assert_eq!(frame.data.len(), 256 * 256 * 4);
    assert!(frame.grain_count > 0);
    assert!(frame.data.as_chunks::<4>().0.iter().any(|px| px[3] > 0));
    let state = AppState::default();
    let generation_id = state.begin_generation();
    let p = params();
    let cancelled = generate_grain_blocking(&state, &p, generation_id, &|| true);
    assert!(cancelled.is_err());
}

#[test]
fn resize_premultiplied_preserves_colour_on_alpha_edges() {
    let mut img: RgbaImage = ImageBuffer::new(3, 1);
    img.put_pixel(0, 0, Rgba([220, 200, 180, 255]));
    img.put_pixel(1, 0, Rgba([0, 0, 0, 0]));
    img.put_pixel(2, 0, Rgba([220, 200, 180, 255]));
    let up = resize_rgba_premultiplied(&img, 9, 1);
    let mut checked = 0;
    for x in 0..9 {
        let pixel = up.get_pixel(x, 0);
        if pixel[3] > 20 && pixel[3] < 240 {
            checked += 1;
            assert!(
                (pixel[0] as i32 - 220).abs() <= 4,
                "R {} at x={}",
                pixel[0],
                x
            );
            assert!(
                (pixel[1] as i32 - 200).abs() <= 4,
                "G {} at x={}",
                pixel[1],
                x
            );
            assert!(
                (pixel[2] as i32 - 180).abs() <= 4,
                "B {} at x={}",
                pixel[2],
                x
            );
        }
    }
    assert!(checked > 0, "expected transparent edge pixels");
    let same = resize_rgba_premultiplied(&img, 3, 1);
    assert_eq!(same.get_pixel(0, 0).0, [220, 200, 180, 255]);
}

#[test]
fn compositing_handles_base_alpha_and_overlay_response() {
    let out = composite_pixel(Rgba([0, 0, 0, 0]), Rgba([200, 100, 50, 128]), false);
    assert!((out[3] as i32 - 128).abs() <= 1, "alpha {}", out[3]);
    assert_eq!([out[0], out[1], out[2]], [200, 100, 50]);

    let out = composite_pixel(
        Rgba([100, 100, 100, 255]),
        Rgba([200, 200, 200, 128]),
        false,
    );
    assert!((out[0] as i32 - 150).abs() <= 1, "flat {}", out[0]);
    assert_eq!(out[3], 255);

    let black = composite_pixel(Rgba([0, 0, 0, 255]), Rgba([255, 255, 255, 255]), true);
    assert_eq!(black[0], 0);
    let white = composite_pixel(Rgba([255, 255, 255, 255]), Rgba([128, 128, 128, 255]), true);
    assert_eq!(white[0], 255);
    let mid = composite_pixel(Rgba([140, 140, 140, 255]), Rgba([200, 200, 200, 128]), true);
    let flat = composite_pixel(
        Rgba([140, 140, 140, 255]),
        Rgba([200, 200, 200, 128]),
        false,
    );
    assert!(
        mid[0] > flat[0],
        "overlay upper-midtone {} should exceed flat {}",
        mid[0],
        flat[0]
    );
}

#[test]
fn composite_images_matches_dimensions() {
    let base = ImageBuffer::from_pixel(2, 2, Rgba([10u8, 20, 30, 255]));
    let grain = ImageBuffer::from_pixel(2, 2, Rgba([200u8, 200, 200, 0]));
    let same = composite_images(&base, &grain, false).unwrap();
    assert_eq!(same.get_pixel(0, 0).0, [10, 20, 30, 255]);
    let wrong = ImageBuffer::from_pixel(1, 2, Rgba([0u8, 0, 0, 0]));
    assert!(composite_images(&base, &wrong, false).is_err());
}

#[test]
fn sanitize_png_filename_rejects_paths_and_non_png() {
    assert_eq!(
        sanitize_png_filename("grain_Kodak_Tri-X_400.png").unwrap(),
        "grain_Kodak_Tri-X_400.png"
    );
    assert_eq!(sanitize_png_filename("UPPER.PNG").unwrap(), "UPPER.PNG");
    for bad in [
        "",
        "../evil.png",
        "/tmp/evil.png",
        "sub/evil.png",
        "evil.jpg",
        ".hidden.png",
        "a\\b.png",
    ] {
        assert!(
            sanitize_png_filename(bad).is_err(),
            "should reject {:?}",
            bad
        );
    }
}

#[test]
fn write_png_unique_does_not_overwrite() {
    let dir = std::env::temp_dir().join(format!("fgp-png-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let img = ImageBuffer::from_pixel(2, 2, Rgba([1u8, 2, 3, 255]));
    let first = write_png_unique(&dir, "grain.png", &img).unwrap();
    let second = write_png_unique(&dir, "grain.png", &img).unwrap();
    assert_eq!(first, "grain.png");
    assert_eq!(second, "grain-1.png");
    assert!(dir.join(&first).is_file());
    assert!(dir.join(&second).is_file());
    let decoded = decode_oriented_image(&std::fs::read(dir.join(&first)).unwrap()).unwrap();
    assert_eq!(decoded.dimensions(), (2, 2));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn decode_oriented_image_applies_exif_orientation() {
    // 64x32 JPEG with EXIF Orientation=6 (rotate 90 CW); oriented size is 32x64.
    let fixture = concat!(
            "/9j/4AAQSkZJRgABAQAASABIAAD/4QBYRXhpZgAATU0AKgAAAAgAAgESAAMAAAABAAYAAIdpAAQAAAABAAAAJgAAAAAAA6ABAAMA",
            "AAABAAEAAKACAAQAAAABAAAAQKADAAQAAAABAAAAIAAAAAD/7QA4UGhvdG9zaG9wIDMuMAA4QklNBAQAAAAAAAA4QklNBCUAAAAA",
            "ABDUHYzZjwCyBOmACZjs+EJ+/8AAEQgAIABAAwEiAAIRAQMRAf/EAB8AAAEFAQEBAQEBAAAAAAAAAAABAgMEBQYHCAkKC//EALUQ",
            "AAIBAwMCBAMFBQQEAAABfQECAwAEEQUSITFBBhNRYQcicRQygZGhCCNCscEVUtHwJDNicoIJChYXGBkaJSYnKCkqNDU2Nzg5OkNE",
            "RUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6g4SFhoeIiYqSk5SVlpeYmZqio6Slpqeoqaqys7S1tre4ubrCw8TFxsfIycrS",
            "09TV1tfY2drh4uPk5ebn6Onq8fLz9PX29/j5+v/EAB8BAAMBAQEBAQEBAQEAAAAAAAABAgMEBQYHCAkKC//EALURAAIBAgQEAwQH",
            "BQQEAAECdwABAgMRBAUhMQYSQVEHYXETIjKBCBRCkaGxwQkjM1LwFWJy0QoWJDThJfEXGBkaJicoKSo1Njc4OTpDREVGR0hJSlNU",
            "VVZXWFlaY2RlZmdoaWpzdHV2d3h5eoKDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ",
            "2uLj5OXm5+jp6vLz9PX29/j5+v/bAEMAAgICAgICAwICAwUDAwMFBgUFBQUGCAYGBgYGCAoICAgICAgKCgoKCgoKCgwMDAwMDA4O",
            "Dg4ODw8PDw8PDw8PD//bAEMBAgICBAQEBwQEBxALCQsQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQ",
            "EBAQEBAQEP/dAAQABP/aAAwDAQACEQMRAD8A/cr4g+P/AAn8LvB2qePfHF+um6Lo8Xm3EzAnAJCqqqMlndiFVRyWIAr8b/iB/wAF",
            "d9Vl1Kaz+EvgSE2aE7LnV5neSRR/EYLcoE/7+tX13/wU9Yp+yNrx9dQ03/0oWv5mLJhJaaih5zCg/wDI0daRirXGld2P1R/4e0/t",
            "C548PeGP+/Vz/wDJdH/D2n9oX/oXvDH/AH6uf/kuvu7wT45+H2meC9CsBomlx/Z7G1Q/6JBywiUHPydSetdOfiR4AU4/sfTMjP8A",
            "y6QdP++KyjO6Tsb1acIycbvT+u5+dX/D2n9oX/oXvDH/AH6uf/kugf8ABWn9oXP/ACL3hj/v1c//ACXX6L/8LI+Hv/QG0wd/+PSD",
            "/wCIrlfHfjn4eaj4L16w/sXTH+02Fyg/0SD7zRMFx8nY9DTlOyvYKdOEpKN3r/Xc+a/AH/BXjV4tShtPiz4Dh+xuRvuNImdJI1P8",
            "QguC4f8A7+r9a/ZD4d/ELwl8VfBml+P/AANfrqWi6xF5sEygqeCVZWU4KujAqynkEEV/GPfMI7SwQcARSAfTz5K/pe/4JesX/ZK0",
            "ck/8xLUv/R1XJK1zCSs7H//Q+7/+CohI/ZD18jtqGmf+lC1/MppEgMV/uOAIUJ+nnxV/aH8Rfh54R+K3grVfh947sF1LQ9Zi8q4h",
            "YlTgEMrKw5V0YBlYchgCK/Ff4h/8Edtft9Vmvfg78QIBZuSY7bWYXjljU/wm4tw4k47+Uv0q4vSw07O58GT/ABw1iyuJbKLzWigY",
            "opCsQQpwMEcYwOKgHx513j5Zxj/ZfvX1F/w6U/ahXhfFPhnA6f6Rdf8AyHS/8Olf2o/+hp8M/wDgRdf/ACHWcYWSVzerUhKTlZ6/",
            "12Plz/hfOtEEBZxn/Yfn9Kkh+N+s3rx2EomCTMqHKsFAY4JPGMYr6f8A+HSv7Uf/AENPhn/wIuv/AJDpP+HSn7ULcN4p8M4PX/SL",
            "r/5DolC6tcKVSEZKVnp/XY/L7WJAIrHacgxSEH1Bnlr+mP8A4JbEn9kbRie+p6l/6Or4z+H3/BHbxFc6pDe/GH4gW/2NCPMt9Hhe",
            "SWRR/CJ7gII/r5TfSv2n+G/w58H/AAl8E6V8PfAdgum6Jo0XlQQqSx5JZndjyzuxLMx5JJNaSeljCTu7n//Z",
        );
    let bytes = general_purpose::STANDARD.decode(fixture).unwrap();
    let decoded = decode_oriented_image(&bytes).unwrap();
    assert_eq!(decoded.dimensions(), (32, 64));

    let mut png_img: RgbaImage = ImageBuffer::new(2, 3);
    png_img.put_pixel(0, 0, Rgba([9, 8, 7, 255]));
    let mut cursor = Cursor::new(Vec::new());
    png_img.write_to(&mut cursor, ImageFormat::Png).unwrap();
    let decoded = decode_oriented_image(cursor.get_ref()).unwrap();
    assert_eq!(decoded.dimensions(), (2, 3));
    assert_eq!(decoded.get_pixel(0, 0).0, [9, 8, 7, 255]);

    assert!(decode_oriented_image(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>").is_err());
    assert!(decode_oriented_image(b"not an image").is_err());
}

#[test]
fn renders_visible_grain_and_writes_previews() {
    let stocks = load_film_stock_data().expect("fixed.json parses");
    let models = grain_models().expect("grain_model.json parses");
    let p = params();
    let render = |name: &str| -> (usize, f32, f32, f32, Vec<u8>) {
        let stock = &stocks[name];
        let grains = generate_grains_advanced(stock, &p, None, models.get(name)).unwrap();
        let mean_op = grains.iter().map(|g| g.opacity).sum::<f32>() / grains.len() as f32;
        let mean_size = grains.iter().map(|g| g.size).sum::<f32>() / grains.len() as f32;
        let aging = compute_aging_effects(0.0, 20.0, &stock.basic_info.film_type);
        let data = render_grains_parallel(&grains, &p, stock, aging).unwrap();
        let npx = data.len() / 4;
        let mut a_sum: u64 = 0;
        for i in 0..npx {
            a_sum += data[i * 4 + 3] as u64;
        }
        (
            grains.len(),
            mean_op,
            mean_size,
            a_sum as f32 / npx as f32,
            data,
        )
    };

    let (tri_n, tri_op, tri_size, tri_a, _) = render("Kodak Tri-X 400");
    let (vel_n, vel_op, vel_size, vel_a, _) = render("Fuji Velvia 50");
    assert!(tri_n > 0 && vel_n > 0, "grains should be generated");
    assert!(
        tri_a > 0.0 && vel_a > 0.0,
        "render should contain visible grain"
    );
    assert!(
        tri_op > vel_op,
        "Tri-X grain opacity ({:.3}) should exceed Velvia ({:.3})",
        tri_op,
        vel_op
    );
    assert!(
        tri_size > vel_size,
        "Tri-X grain size ({:.3}) should exceed Velvia ({:.3})",
        tri_size,
        vel_size
    );

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/preview");
    std::fs::create_dir_all(&out).ok();
    for name in [
        "Kodak Tri-X 400",
        "Kodak T-Max 100",
        "Kodak Portra 400",
        "Kodak Ektar 100",
        "Fuji Velvia 50",
        "Fuji Acros 100",
        "Ilford HP5 Plus",
        "CineStill 800T",
        "Kodak Vision3 250D",
        "CineStill 400D",
    ] {
        let stock = &stocks[name];
        let grains = generate_grains_advanced(stock, &p, None, models.get(name)).unwrap();
        let aging = compute_aging_effects(0.0, 20.0, &stock.basic_info.film_type);
        let data = render_grains_parallel(&grains, &p, stock, aging).unwrap();
        let mut img: RgbaImage =
            ImageBuffer::from_raw(p.width, p.height, data).expect("valid image buffer");
        for px in img.pixels_mut() {
            let a = px[3] as u16;
            px[0] = ((px[0] as u16 * a) / 255) as u8;
            px[1] = ((px[1] as u16 * a) / 255) as u8;
            px[2] = ((px[2] as u16 * a) / 255) as u8;
            px[3] = 255;
        }
        let file = out.join(format!("{}.png", name.replace(' ', "_")));
        img.save(&file).expect("preview should save");
    }
}

#[test]
fn grain_is_resolution_independent() {
    let stocks = load_film_stock_data().expect("fixed.json parses");
    let models = grain_models().expect("grain_model.json parses");
    let stats = |w: u32, h: u32| {
        let mut p = params();
        p.width = w;
        p.height = h;
        let grains = generate_grains_advanced(
            &stocks["Kodak Tri-X 400"],
            &p,
            None,
            models.get("Kodak Tri-X 400"),
        )
        .expect("generation should succeed");
        let mean = grains.iter().map(|g| g.size).sum::<f32>() / grains.len() as f32;
        (grains.len(), mean)
    };
    let (n_lo, s_lo) = stats(1024, 1024);
    let (n_hi, s_hi) = stats(2048, 2048);
    assert_eq!(
        n_lo, n_hi,
        "grain count must not grow with canvas resolution"
    );
    assert!(
        (s_hi / s_lo - 2.0).abs() < 0.05,
        "grain size should double when the canvas doubles: {:.2} -> {:.2}",
        s_lo,
        s_hi
    );
    let (n_small, s_small) = stats(512, 512);
    assert!(
        (n_small as f32 / n_lo as f32 - 0.25).abs() < 0.01,
        "small canvases keep area-scaled density"
    );
    assert!(
        (s_small / s_lo - 1.0).abs() < 0.05,
        "small canvases keep the baseline grain size: {:.3} vs {:.3}",
        s_small,
        s_lo
    );
}

#[test]
fn color_crossover_shifts_colour_films_only() {
    let cross = ColorCrossover {
        red_to_green: 0.05,
        red_to_blue: 0.03,
        green_to_red: 0.04,
        green_to_blue: 0.05,
        blue_to_red: 0.02,
        blue_to_green: 0.02,
    };
    let mut c = [0.7f32, 0.7, 0.7];
    apply_color_crossover(&mut c, &cross);
    assert!(
        (c[0] - 0.7).abs() > 0.005 || (c[1] - 0.7).abs() > 0.005 || (c[2] - 0.7).abs() > 0.005,
        "crossover should visibly shift the colour: {:?}",
        c
    );
    let bw = ColorCrossover {
        red_to_green: 1.0,
        red_to_blue: 1.0,
        green_to_red: 1.0,
        green_to_blue: 1.0,
        blue_to_red: 1.0,
        blue_to_green: 1.0,
    };
    let mut d = [0.7f32, 0.7, 0.7];
    apply_color_crossover(&mut d, &bw);
    assert_eq!(d, [0.7, 0.7, 0.7]);
}

#[test]
fn measured_profiles_load_and_modulate_density() {
    let mp = measured_profiles().expect("measured_profiles.json should parse");
    let hp5 = mp
        .scan_profiles
        .get("Ilford HP5 Plus")
        .expect("HP5 Plus measured profile present");
    assert_eq!(hp5.n_frames, 114);
    assert!(hp5.density_bins.len() >= 20);
    assert_eq!(hp5.license, "CC BY 4.0");
    let s_dark = density_grain_scale(hp5, 0.05);
    let s_mid = density_grain_scale(hp5, 0.25);
    let s_bright = density_grain_scale(hp5, 0.90);
    for s in [s_dark, s_mid, s_bright] {
        assert!(s.is_finite() && (0.45..=1.55).contains(&s), "scale={s}");
    }
    assert!(
        s_mid > s_dark + 0.1 && s_mid > s_bright + 0.1,
        "HP5 EI 1600 peaks between the endpoints: dark={s_dark:.3}, mid={s_mid:.3}, bright={s_bright:.3}"
    );

    // Kodak VISION3 500T vector-digitized RGB granularity curve (H-1-5219t, TI2647C)
    let k5219 = mp
        .datasheet_granularity_curves
        .get("Kodak Vision3 500T")
        .expect("5219 curves present");
    let rms_at_1 = |ch: &str| {
        k5219.channels[ch]
            .points
            .iter()
            .find(|p| (p.d_above_dmin - 1.0).abs() < 0.01)
            .unwrap()
            .rms
    };
    let (r, g, b) = (rms_at_1("red"), rms_at_1("green"), rms_at_1("blue"));
    assert!((g - 7.03).abs() < 0.05, "green RMS @ D+1.0 was {g}");
    assert!(b > g && g > r, "expected B > G > R, got R={r} G={g} B={b}");

    // Verify full VISION3 progression: 50D < 250D < 500T green-channel RMS @ D-min+1.0
    let g_at_1 = |name: &str| {
        mp.datasheet_granularity_curves[name].channels["green"]
            .points
            .iter()
            .find(|p| (p.d_above_dmin - 1.0).abs() < 0.01)
            .unwrap()
            .rms
    };
    assert!(
        g_at_1("Kodak Vision3 50D") < g_at_1("Kodak Vision3 250D")
            && g_at_1("Kodak Vision3 250D") < g_at_1("Kodak Vision3 500T"),
        "expected 50D < 250D < 500T green RMS"
    );
}

#[test]
fn composite_halation_blooms_highlights_not_dark_images() {
    let hal = HalationModel {
        enabled: true,
        intensity: Some("strong".to_string()),
        color: Some("#ff3b1f".to_string()),
        radius_um: Some(120.0),
    };
    // Pure dark image receives zero halation
    let mut dark: RgbaImage = ImageBuffer::from_pixel(64, 64, Rgba([10, 10, 12, 255]));
    let before = dark.clone();
    apply_composite_halation(&mut dark, &hal);
    assert_eq!(dark.as_raw(), before.as_raw());

    // Bright spotlight on black blooms red-orange (R > G > B) onto surrounding dark pixels
    let mut spot: RgbaImage = ImageBuffer::from_pixel(64, 64, Rgba([0, 0, 0, 255]));
    for y in 30..34 {
        for x in 30..34 {
            spot.put_pixel(x, y, Rgba([255, 255, 255, 255]));
        }
    }
    apply_composite_halation(&mut spot, &hal);
    let halo = spot.get_pixel(28, 32);
    assert!(
        halo[0] > 10 && halo[0] > halo[1] && halo[1] > halo[2],
        "expected red-orange bloom around spotlight, got {:?}",
        halo
    );
    let far = spot.get_pixel(2, 2);
    assert_eq!(far[0], 0, "far dark corner should stay dark: {:?}", far);
}

#[test]
fn resolution_scaling_alpha_stats_are_bounded_and_finite() {
    let stocks = load_film_stock_data().expect("fixed.json parses");
    let stock = stocks.get("Kodak Tri-X 400").expect("Tri-X present");
    let model = grain_models().expect("grain_model").get("Kodak Tri-X 400");
    let aging = AgingEffects {
        fog_density: 0.0,
        warm_shift: 0.0,
        grain_boost: 1.0,
    };
    let stats = |size: u32| {
        let mut p = params();
        p.width = size;
        p.height = size;
        p.film_stock = "Kodak Tri-X 400".to_string();
        let grains = generate_grains_advanced(stock, &p, None, model).unwrap();
        let raw = render_grains_parallel(&grains, &p, stock, aging).unwrap();
        let alphas: Vec<f64> = raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|px| px[3] as f64 / 255.0)
            .collect();
        let mean = alphas.iter().sum::<f64>() / alphas.len() as f64;
        let var = alphas.iter().map(|a| (a - mean).powi(2)).sum::<f64>() / alphas.len() as f64;
        (mean, var.sqrt())
    };
    let (m256, sd256) = stats(256);
    let (m512, sd512) = stats(512);
    assert!(m256.is_finite() && m512.is_finite() && sd256 > 0.01 && sd512 > 0.01);
    assert!(m256 > 0.02 && m512 > 0.02 && m256 < 0.95 && m512 < 0.95);
}

#[test]
fn aerocolor_development_series_is_described_for_the_film_panel() {
    let grain = grain_json().expect("grain json");
    let gm = &grain["films"]["Kodak Aerocolor IV 2460"];
    let text = fmt_development_series(gm.get("development_series").unwrap()).unwrap();
    assert!(text.contains("8.5 at normal"), "{text}");
    assert!(text.contains("13.0 at +0.32 stops"), "{text}");
    assert!(text.contains("15.5 at +0.64 stops"), "{text}");
    assert!(text.contains("48 µm"));
    // Stocks without a measured series do not claim one.
    let other = &grain["films"]["Kodak Tri-X 400"];
    assert!(fmt_development_series(&serde_json::Value::Null).is_none());
    assert!(other.get("development_series").is_some_and(|v| v.is_null()));
}
