// expect: E203 import-cycle @2:24
import { E as e } from "./entry.js"

export const l = e
