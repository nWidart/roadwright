// Run the web map's drawing code in Node and write down what it draws. The
// build machines install no packages for the phones, so a small stand-in
// takes the place of Pixi. A web module that needs a new name from Pixi
// fails to load here, with the name in the message.
import { registerHooks } from 'node:module';

const PIXI = new URL('./pixi.mjs', import.meta.url).href;

registerHooks({
  resolve(path, context, next) {
    if (path === 'pixi.js') return { url: PIXI, shortCircuit: true };
    // The web game leaves the extension out of its own imports.
    return next(path.startsWith('.') && !/\.\w+$/.test(path) ? path + '.ts' : path, context);
  },
});
