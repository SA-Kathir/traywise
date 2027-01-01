import { modules, type Size } from "../modules";
import type { ModuleId, Reading } from "../bindings";

/** One thing the gallery can show: a tile (by id) at a size, with its name and a note on what it is. */
export type TileOption = { id: string; size: Size; name: string; icon?: string; note?: string; readings?: [Reading, Reading] };

/** The one group of a module whose tiles are a choice of one tile. */
const CHOICE = "*";

/** The tile a kind belongs to: itself, the tile it is a variant of, or its module's one tile with a choice. */
export const groupOf = (module: ModuleId, kind: string) => (modules[module].choice ? CHOICE : (modules[module].tiles[kind].group ?? kind));

/** What a group is called. */
export const nameOf = (module: ModuleId, group: string) => (group === CHOICE ? modules[module].name : modules[module].tiles[group].name);

/** Every tile (by kind) in `group`: the base tile first, then its variants. */
export const kindsIn = (module: ModuleId, group: string) =>
  Object.keys(modules[module].tiles)
    .filter((kind) => groupOf(module, kind) === group)
    .sort((a, b) => Number(b === group) - Number(a === group));

/** The module's groups that still have something to add to a board with `onBoard` on it: a tile and its
 *  variants count as one, but a tile with a choice can be there once for each. */
export const freeGroups = (module: ModuleId, onBoard: Set<string>) =>
  [...new Set(Object.keys(modules[module].tiles).map((kind) => groupOf(module, kind)))].filter((group) => {
    const there = kindsIn(module, group).map((kind) => onBoard.has(`${module}/${kind}`));
    return group === CHOICE ? !there.every(Boolean) : !there.some(Boolean);
  });

const cells = (size: Size) => size.split("x").map(Number) as [w: number, h: number];

/** Everything a tile and its variants come in, smallest first (a row, then wider, then a row taller); for a
 *  tile with a choice, in the order of its choices. */
export function optionsOf(module: ModuleId, group: string): TileOption[] {
  const options = kindsIn(module, group).flatMap((kind) => {
    const t = modules[module].tiles[kind];
    return t.sizes.map((size) => ({ id: `${module}/${kind}`, size, name: t.name, icon: t.icon, note: t.notes?.[size] }));
  });
  return group === CHOICE ? options : options.sort((a, b) => cells(a.size)[1] - cells(b.size)[1] || cells(a.size)[0] - cells(b.size)[0]);
}
