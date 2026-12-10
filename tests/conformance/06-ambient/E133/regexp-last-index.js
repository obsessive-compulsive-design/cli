// expect: E133 removed-global-or-member @6:8
// A regex is not rewound by hand: `matchAll` walks every match.
/** The digits. */
const digits = /\d+/gv

digits.lastIndex = 0

export { digits }
