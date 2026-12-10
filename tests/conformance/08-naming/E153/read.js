// expect: E153 underscore-prefix @10:28
// `_scale` says nothing reads it, and the body does.
/**
 * Area.
 *
 * @param size The size.
 * @param _scale The scale.
 * @returns What it gives.
 */
export const area = (size, _scale) => size * _scale
