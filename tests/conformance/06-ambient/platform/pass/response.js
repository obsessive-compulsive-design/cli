// Generated from ambient/platform/*.toml, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform
const response = new Response("body")

/** Use 1. */
export const use1 = [new Response()]

/** Use 2. */
export const use2 = [Response.error()]

/** Use 3. */
export const use3 = [Response.redirect("a")]

/** Use 4. */
export const use4 = [Response.json(1)]

/** Use 5. */
export const use5 = [response.type]

/** Use 6. */
export const use6 = [response.url]

/** Use 7. */
export const use7 = [response.redirected]

/** Use 8. */
export const use8 = [response.status]

/** Use 9. */
export const use9 = [response.ok]

/** Use 10. */
export const use10 = [response.statusText]

/** Use 11. */
export const use11 = [response.headers]

/** Use 12. */
export const use12 = [response.clone()]

/** Use 13. */
export const use13 = [response.body]

/** Use 14. */
export const use14 = [response.bodyUsed]

/** Use 15. */
export const use15 = [response.arrayBuffer()]

/** Use 16. */
export const use16 = [response.blob()]

/** Use 17. */
export const use17 = [response.bytes()]

/** Use 18. */
export const use18 = [response.formData()]

/** Use 19. */
export const use19 = [response.json()]

/** Use 20. */
export const use20 = [response.text()]
