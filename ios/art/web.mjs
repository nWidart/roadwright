// Run the web map's drawing code in Bun and write down what it draws. The
// build machines install no packages for the phones, so a small stand-in
// takes the place of Pixi. A web module that needs a new name from Pixi
// fails to load here, with the name in the message.
import { plugin } from 'bun';
import { fileURLToPath } from 'node:url';

const path = fileURLToPath(new URL('./pixi.mjs', import.meta.url));

plugin({
  name: 'pixi-stand-in',
  setup(build) {
    build.onResolve({ filter: /^pixi\.js$/ }, () => ({ path }));
  },
});
