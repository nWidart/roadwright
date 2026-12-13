import type { setupNotes } from '../inspection/notes';
import type { TownMap } from '../map/scene';
import type { PointerInput } from '../input/pointer';
import type { SoundName } from '../sound';
import type { roadPreview } from './preview';
import type { setupToolbar } from './toolbar';

export type Toolbar = ReturnType<typeof setupToolbar>;
export type Drawing = ReturnType<typeof roadPreview>;

/** The map and feedback shared by the tools in one game. */
export interface ToolContext extends TownMap {
  input: PointerInput;
  reach(): number;
  report(message: string, sound?: SoundName): void;
  showChips: ReturnType<typeof setupNotes>['showChips'];
  showPreview(): void;
}
