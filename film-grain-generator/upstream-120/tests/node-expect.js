// Minimal Node assertion adapter for the unmodified upstream test cases.
// Keeps the legacy package and its dependency lock unchanged.
import assert from 'node:assert/strict';
export { describe, it } from 'node:test';
export function expect(actual) {
    return {
        toBe: expected => assert.strictEqual(actual, expected),
        toEqual: expected => assert.deepStrictEqual(actual, expected),
        toBeCloseTo: (expected, digits = 2) => assert.ok(Math.abs(actual - expected) < 0.5 * 10 ** -digits),
        toBeGreaterThan: expected => assert.ok(actual > expected),
        toBeGreaterThanOrEqual: expected => assert.ok(actual >= expected),
        toBeLessThanOrEqual: expected => assert.ok(actual <= expected),
        toHaveLength: expected => assert.strictEqual(actual.length, expected),
        toBeInstanceOf: expected => assert.ok(actual instanceof expected),
        toThrow: expected => assert.throws(actual, expected),
    };
}
