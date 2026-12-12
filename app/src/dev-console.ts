// The console: a line to type commands into, for testing the game. The
// key left of 1 opens and closes it. It knows nothing of the game itself:
// the page gives it the commands.

import { element } from './dom';

export interface Command {
  name: string;
  /** What follows the name, as `help` shows it, such as `[on|off]`. */
  args?: string;
  about: string;
  /** Does the command with the words typed after its name. Returns what
   *  to show, or throws an error that says what was wrong. */
  run: (args: string[]) => string | void;
}

/** How many lines the console keeps. */
const KEPT = 100;

export class DevConsole {
  private readonly panel = element('section', {
    id: 'dev-console',
    className: 'card',
    hidden: true,
    ariaLabel: 'Console',
  });
  private readonly log = element('ol', { id: 'dev-console-log', ariaLive: 'polite' });
  private readonly input = document.createElement('input');
  private readonly commands = new Map<string, Command>();
  /** The commands typed, oldest first, and the one the arrows are on. */
  private readonly typed: string[] = [];
  private back = 0;

  constructor(commands: Command[]) {
    for (const command of [...commands, ...this.ownCommands()]) this.commands.set(command.name, command);
    Object.assign(this.input, {
      type: 'text',
      placeholder: 'Type help',
      spellcheck: false,
      ariaLabel: 'Command',
    });
    this.input.setAttribute('autocomplete', 'off');
    this.input.addEventListener('keydown', (event) => this.key(event));
    this.panel.append(this.log, this.input);
    document.body.append(this.panel);
  }

  toggle() {
    this.panel.hidden = !this.panel.hidden;
    if (this.panel.hidden) this.input.blur();
    else this.input.focus();
  }

  /** Runs `line`, and returns what it says. */
  private run(line: string): string {
    const [name = '', ...args] = line.trim().split(/\s+/);
    if (!name) return '';
    const command = this.commands.get(name.toLowerCase());
    if (!command) return `No command ${name}. Type help.`;
    try {
      return command.run(args) ?? '';
    } catch (error) {
      return error instanceof Error ? error.message : String(error);
    }
  }

  private ownCommands(): Command[] {
    return [
      {
        name: 'help',
        about: 'Lists the commands',
        run: () =>
          [...this.commands.values()]
            .map(({ name, args, about }) => `${args ? `${name} ${args}` : name}: ${about}`)
            .join('\n'),
      },
      {
        name: 'clear',
        about: 'Empties the console',
        run: () => void this.log.replaceChildren(),
      },
    ];
  }

  private key(event: KeyboardEvent) {
    // The keys typed here are not for the game.
    event.stopPropagation();
    if (event.code === 'Backquote' || event.key === 'Escape') {
      event.preventDefault();
      this.toggle();
    } else if (event.key === 'Enter') {
      event.preventDefault();
      const line = this.input.value;
      this.input.value = '';
      if (!line.trim()) return;
      this.typed.push(line);
      this.back = 0;
      this.write(`> ${line}`, 'typed');
      const said = this.run(line);
      if (said) this.write(said);
    } else if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
      event.preventDefault();
      this.back = Math.max(0, Math.min(this.typed.length, this.back + (event.key === 'ArrowUp' ? 1 : -1)));
      this.input.value = this.back === 0 ? '' : this.typed[this.typed.length - this.back];
    }
  }

  private write(text: string, className = '') {
    this.log.append(element('li', { textContent: text, className }));
    while (this.log.children.length > KEPT) this.log.firstElementChild!.remove();
    this.log.scrollTop = this.log.scrollHeight;
  }
}
