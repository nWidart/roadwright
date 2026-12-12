/** Tab bars share one Tab stop. Other groups keep the native behaviour of
 *  their buttons, links or radio choices. */
class ButtonGroup extends HTMLElement {
  constructor() {
    super();
    this.addEventListener('keydown', event => {
      if (this.role !== 'tablist' || !(event.target instanceof HTMLButtonElement)) return;
      const tabs = [...this.querySelectorAll<HTMLButtonElement>(':scope > [role=tab]:not([hidden], :disabled)')];
      const at = tabs.indexOf(event.target);
      if (at < 0) return;
      let next;
      switch (event.key) {
        case 'Home': next = 0; break;
        case 'End': next = tabs.length - 1; break;
        case 'ArrowLeft': next = (at + tabs.length - 1) % tabs.length; break;
        case 'ArrowRight': next = (at + 1) % tabs.length; break;
        default: return;
      }
      event.preventDefault();
      tabs[next].click();
      tabs[next].focus();
    });
  }
}

customElements.define('button-group', ButtonGroup);
