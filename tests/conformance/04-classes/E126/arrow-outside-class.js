// expect: E126 this-outside-class @8:27
// An arrow takes the `this` around it, and outside a class there is none.
/**
 * Name.
 *
 * @returns What it gives.
 */
export const name = () => this.name
