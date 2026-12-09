// A test file may assign a global, to put a fake of its type in its place: no diagnostic.
const real = fetch

const answer = () => Promise.resolve(new Response("fake"))

const fake = () => {
  fetch = answer
}

const restore = () => {
  fetch = real
}

beforeEach(fake)

afterEach(restore)
