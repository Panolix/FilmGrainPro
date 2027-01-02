/* Suite Custom Dark Dropdown (0ms open / 80ms fade close, full keyboard + ARIA)
 * Progressively enhances every <select> while keeping the native <select> synced
 * so existing form submits, .value reads, and 'change' listeners keep working. */
(() => {
  if (window.__suiteCustomSelectInit) return;
  window.__suiteCustomSelectInit = true;

  let openWrap = null;
  let counter = 0;
  const wrapBySelect = new WeakMap();

  function closeOpen(restoreFocus = false) {
    if (!openWrap) return;
    const wrap = openWrap;
    openWrap = null;
    wrap.classList.remove("is-open");
    const trig = wrap.querySelector(".csd-trigger");
    if (trig) {
      trig.setAttribute("aria-expanded", "false");
      if (restoreFocus) trig.focus();
    }
  }

  function syncTrigger(select, wrap) {
    const labelEl = wrap.querySelector(".csd-label");
    const trig = wrap.querySelector(".csd-trigger");
    const opt = select.options[select.selectedIndex];
    if (labelEl) labelEl.textContent = opt ? opt.textContent : "";
    if (trig) trig.disabled = select.disabled;
    wrap.classList.toggle("is-disabled", select.disabled);
  }

  function syncEnhancedSelect(select) {
    const wrap = wrapBySelect.get(select);
    if (wrap) syncTrigger(select, wrap);
  }

  // Programmatic `.value` / `.selectedIndex` assignments do not fire `change`
  // and do not mutate attributes, so mirror them into the visible trigger.
  const selectProto = HTMLSelectElement.prototype;
  for (const property of ["value", "selectedIndex"]) {
    const descriptor = Object.getOwnPropertyDescriptor(selectProto, property);
    if (!descriptor?.get || !descriptor?.set) continue;
    Object.defineProperty(selectProto, property, {
      configurable: true,
      enumerable: descriptor.enumerable,
      get: descriptor.get,
      set(value) {
        descriptor.set.call(this, value);
        syncEnhancedSelect(this);
      },
    });
  }

  function buildMenu(select, wrap) {
    const menu = wrap.querySelector(".csd-menu");
    menu.innerHTML = "";
    const activeVal = select.value;
    Array.from(select.options).forEach((opt, idx) => {
      if (opt.hidden) return;
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "csd-option" + (opt.value === activeVal ? " is-selected" : "");
      btn.setAttribute("role", "option");
      btn.setAttribute("aria-selected", opt.value === activeVal ? "true" : "false");
      btn.dataset.index = String(idx);
      btn.disabled = opt.disabled;
      const txt = document.createElement("span");
      txt.textContent = opt.textContent;
      btn.appendChild(txt);
      if (opt.value === activeVal) {
        const chk = document.createElement("span");
        chk.className = "csd-check";
        chk.setAttribute("aria-hidden", "true");
        chk.textContent = "✓";
        btn.appendChild(chk);
      }
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        if (opt.disabled) return;
        const prev = select.selectedIndex;
        select.selectedIndex = idx;
        closeOpen(true);
        if (prev !== idx) {
          select.dispatchEvent(new Event("input", { bubbles: true }));
          select.dispatchEvent(new Event("change", { bubbles: true }));
        }
      });
      menu.appendChild(btn);
    });
  }

  function positionMenu(wrap) {
    const menu = wrap.querySelector(".csd-menu");
    const rect = wrap.getBoundingClientRect();
    const spaceBelow = window.innerHeight - rect.bottom;
    const estH = Math.min(menu.scrollHeight || 220, 260);
    const flip = spaceBelow < estH + 12 && rect.top > estH + 12;
    wrap.classList.toggle("is-flip", flip);
  }

  function openMenu(select, wrap) {
    if (select.disabled) return;
    if (openWrap === wrap) {
      closeOpen(false);
      return;
    }
    closeOpen(false);
    buildMenu(select, wrap);
    wrap.classList.add("is-open");
    positionMenu(wrap);
    openWrap = wrap;
    const trig = wrap.querySelector(".csd-trigger");
    trig.setAttribute("aria-expanded", "true");
    const sel = wrap.querySelector(".csd-option.is-selected:not(:disabled)") || wrap.querySelector(".csd-option:not(:disabled)");
    if (sel) sel.focus({ preventScroll: true });
  }

  function enhance(select) {
    if (select.dataset.csdEnhanced === "1" || select.multiple || select.size > 1) return;
    if (select.closest("[data-native-select]")) return;
    select.dataset.csdEnhanced = "1";

    const id = `csd-menu-${++counter}`;
    const wrap = document.createElement("div");
    wrap.className = "csd";
    wrapBySelect.set(select, wrap);
    if (select.className) wrap.dataset.sourceClass = select.className;

    // Copy explicit width constraint if parent expects inline-sized selects (e.g. export format)
    const computedStyle = getComputedStyle(select);
    if (select.style.width) wrap.style.width = select.style.width;
    else if (computedStyle.width === "auto") wrap.style.width = "auto";

    select.parentNode.insertBefore(wrap, select);
    wrap.appendChild(select);
    select.classList.add("csd-native");
    select.setAttribute("tabindex", "-1");
    select.setAttribute("aria-hidden", "true");

    const trig = document.createElement("button");
    trig.type = "button";
    trig.className = "csd-trigger";
    trig.setAttribute("role", "combobox");
    trig.setAttribute("aria-haspopup", "listbox");
    trig.setAttribute("aria-expanded", "false");
    trig.setAttribute("aria-controls", id);
    const ariaLabel = select.getAttribute("aria-label");
    if (ariaLabel) {
      trig.setAttribute("aria-label", ariaLabel);
    } else {
      const labels = Array.from(select.labels || []);
      const labelIds = labels.map((label, index) => {
        if (!label.id) label.id = `${id}-label-${index}`;
        return label.id;
      });
      if (labelIds.length) trig.setAttribute("aria-labelledby", labelIds.join(" "));
    }
    const describedBy = select.getAttribute("aria-describedby");
    if (describedBy) trig.setAttribute("aria-describedby", describedBy);
    const lbl = document.createElement("span");
    lbl.className = "csd-label";
    trig.appendChild(lbl);
    trig.insertAdjacentHTML(
      "beforeend",
      '<svg class="csd-chevron" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>'
    );
    wrap.appendChild(trig);

    // Keep <label for="selectId"> clicking focused on the visible trigger
    if (select.id) {
      document.querySelectorAll(`label[for="${CSS.escape(select.id)}"]`).forEach((l) => {
        l.addEventListener("click", (e) => {
          if (e.target.closest(".csd")) return;
          e.preventDefault();
          trig.focus();
          openMenu(select, wrap);
        });
      });
    }

    const menu = document.createElement("div");
    menu.className = "csd-menu";
    menu.id = id;
    menu.setAttribute("role", "listbox");
    wrap.appendChild(menu);

    syncTrigger(select, wrap);

    trig.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      openMenu(select, wrap);
    });
    trig.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        openMenu(select, wrap);
      }
    });
    let typeahead = "";
    let typeaheadTimer = null;
    const clearTypeahead = () => {
      typeahead = "";
      clearTimeout(typeaheadTimer);
      typeaheadTimer = null;
    };

    menu.addEventListener("keydown", (e) => {
      const items = Array.from(menu.querySelectorAll(".csd-option:not(:disabled)"));
      const cur = items.indexOf(document.activeElement);
      if (e.key === "ArrowDown") {
        e.preventDefault();
        clearTypeahead();
        items[(cur + 1) % items.length]?.focus();
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        clearTypeahead();
        items[(cur - 1 + items.length) % items.length]?.focus();
      } else if (e.key === "Home") {
        e.preventDefault();
        clearTypeahead();
        items[0]?.focus();
      } else if (e.key === "End") {
        e.preventDefault();
        clearTypeahead();
        items[items.length - 1]?.focus();
      } else if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        clearTypeahead();
        closeOpen(true);
      } else if (e.key === "Tab") {
        clearTypeahead();
        closeOpen(false);
      } else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
        if (e.key === " " && !typeahead) return;
        e.preventDefault();
        typeahead += e.key.toLowerCase();
        clearTimeout(typeaheadTimer);
        typeaheadTimer = setTimeout(() => {
          typeahead = "";
          typeaheadTimer = null;
        }, 500);
        if (!items.length) return;
        const start = typeahead.length === 1 ? (cur + 1) % items.length : Math.max(cur, 0);
        for (let i = 0; i < items.length; i++) {
          const opt = items[(start + i) % items.length];
          const label = (opt.firstElementChild?.textContent || opt.textContent || "").trim().toLowerCase();
          if (label.startsWith(typeahead)) {
            opt.focus();
            break;
          }
        }
      }
    });

    select.addEventListener("change", () => syncTrigger(select, wrap));
    // Observe dynamic option/disabled/hidden updates from app JS
    new MutationObserver(() => {
      syncTrigger(select, wrap);
      if (openWrap === wrap) buildMenu(select, wrap);
    }).observe(select, { childList: true, attributes: true, attributeFilter: ["disabled", "hidden"], subtree: true, characterData: true });
  }

  function scan(root = document) {
    root.querySelectorAll("select").forEach(enhance);
  }

  document.addEventListener("click", (e) => {
    if (openWrap && !openWrap.contains(e.target)) closeOpen(false);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && openWrap) {
      e.stopImmediatePropagation();
      closeOpen(true);
    }
  });
  window.addEventListener("resize", () => { if (openWrap) positionMenu(openWrap); });

  const start = () => {
    scan();
    new MutationObserver((muts) => {
      for (const m of muts) {
        m.addedNodes.forEach((n) => {
          if (n.nodeType !== 1) return;
          if (n.tagName === "SELECT") enhance(n);
          else if (n.querySelectorAll) scan(n);
        });
      }
    }).observe(document.body, { childList: true, subtree: true });
  };

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start);
  else start();
})();
