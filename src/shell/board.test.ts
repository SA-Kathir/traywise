// Run with `pnpm test` (Node runs TypeScript directly). Boards are drawn as text, rows separated by
// spaces: each cell is its tile's id, "." is empty.
import type { Reading } from "../bindings.ts";
import { cycle, pairOrDefault } from "../modules/system-monitor/readings.ts";
import { add, compact, move, moveToPage, nearestSize, pack, remove, renameReplaced, resize, shift, type Placed } from "./board.ts";

function draw(tiles: Placed[]): string {
  const rows: string[][] = [];
  for (const t of tiles)
    for (let y = t.y; y < t.y + t.h; y++)
      for (let x = t.x; x < t.x + t.w; x++) {
        rows[y] ??= [".", ".", ".", "."];
        if (rows[y][x] !== ".") throw new Error(`${t.id} overlaps ${rows[y][x]}`);
        rows[y][x] = t.id;
      }
  return Array.from(rows, (r) => (r ? r.join("") : "....")).join(" ");
}

function check(name: string, tiles: Placed[], expected: string) {
  const got = draw(tiles);
  if (got !== expected) throw new Error(`${name}: expected "${expected}", got "${got}"`);
  const sorted = [...tiles].sort((a, b) => a.y - b.y || a.x - b.x);
  if (sorted.some((t, i) => t !== tiles[i])) throw new Error(`${name}: not in reading order`);
}

const tile = (id: string, w: number, h: number): Placed => ({ id, w, h, x: 0, y: 0, readings: null });

// Auto-arrange: c (1×1) fills the hole beside a, ahead of the wide b.
const board = pack([tile("a", 1, 1), tile("b", 4, 2), tile("c", 1, 1), tile("d", 2, 2)]);
check("pack", board, "ac.. bbbb bbbb dd.. dd..");
check("pack is stable", pack(board), "ac.. bbbb bbbb dd.. dd..");

// A variant swap keeps the place (and takes the new size).
check("resize as another id, ids", resize(board, "d", 2, 2, true, "e"), "ac.. bbbb bbbb ee.. ee..");

// Auto-arrange: dropping d on a's cell puts d first in the order.
check("move, auto", move(board, "d", 0, 0, true), "ddac dd.. bbbb bbbb");
// Free placement swaps: c dropped on a's cell, and a dropped on c's, trade places.
check("move, free, swap", move(board, "c", 0, 0, false), "ca.. bbbb bbbb dd.. dd..");
check("move, free, swap back", move(board, "a", 1, 0, false), "ca.. bbbb bbbb dd.. dd..");
// b, in d's way, takes the spot d left, then rises as far as it can.
const topRight = move(board, "d", 2, 0, false);
check("move, free, rises", topRight, "acdd ..dd bbbb bbbb");

// A tile in the way goes to the nearest free spot, or below the moved one, whichever is closer.
// c dropped on d's bottom-left cell: d steps right, into the free cells beside c...
const pushed = move(board, "c", 0, 4, false);
check("in the way, nearest free", pushed, "a... bbbb bbbb .dd. cdd.");
// ...and a 1×1 dropped on another, with a free cell beside it, sends it there rather than swapping.
const pair = [{ id: "y", w: 1, h: 1, x: 1, y: 0, readings: null }, { id: "z", w: 1, h: 1, x: 2, y: 1, readings: null }];
check("in the way, free cell beside", move(pair, "z", 1, 0, false), "yz..");
// A big tile with no free spot near is pushed just below the moved one instead.
check("in the way, pushed below", move(board, "a", 0, 1, false), ".c.. a... bbbb bbbb dd.. dd..");
// Dropped, every tile rises, the held one too.
check("compact", compact(move(board, "c", 0, 6, false)), "a... bbbb bbbb dd.. dd.. c...");
check("compact, into a column gap", compact(move(board, "d", 2, 6, false)), "ac.. bbbb bbbb ..dd ..dd");

// Keyboard: d one step earlier lands beside c.
check("shift", shift(board, "d", -1), "acdd ..dd bbbb bbbb");
// c always fills the hole beside a, so there's no later place it can show up in.
check("shift, no visible move", shift(board, "c", 1), "ac.. bbbb bbbb dd.. dd..");
check("shift, at the start", shift(board, "a", -1), "ac.. bbbb bbbb dd.. dd..");

check("resize, auto", resize(board, "a", 2, 1, true), "aac. bbbb bbbb dd.. dd..");
// Free placement: a grows over c's cell; c is pushed down a row, and b and d below it.
check("resize, free", resize(board, "a", 4, 1, false), "aaaa .c.. bbbb bbbb dd.. dd..");
// A tile at the right edge that grows wider moves left to stay on the board.
const right = move(board, "c", 3, 0, false);
check("move to the edge", right, "a..c bbbb bbbb dd.. dd..");
check("resize at the edge", resize(right, "c", 2, 1, false), "a.cc bbbb bbbb dd.. dd..");

check("add, auto", add(board, "e", 1, 1, true), "ace. bbbb bbbb dd.. dd..");
check("add, free, into a gap", add(topRight, "e", 2, 1, false), "acdd eedd bbbb bbbb");

check("remove, auto", remove(board, "a", true), "c... bbbb bbbb dd.. dd..");
check("remove, free", remove(board, "a", false), ".c.. bbbb bbbb dd.. dd..");

// Pages: d goes to page 2 at its size, in its first free spot; page 1 closes the gap.
const [one, two] = moveToPage([board, [tile("e", 2, 1)]], "d", 0, 1, true);
check("to page, from", one, "ac.. bbbb bbbb");
check("to page, to", two, "eedd ..dd");
check("to page, free", moveToPage([board, topRight], "e", 0, 1, false)[0], "ac.. bbbb bbbb dd.. dd..");

// A saved size the module no longer offers becomes the nearest kept one; the page then repacks.
const sized = (sizes: string[], w: number, h: number) => { const n = nearestSize(sizes, { w, h }); return `${n.w}x${n.h}`; };
const migrated = (id: string, sizes: string[], w: number, h: number) => ({ ...tile(id, w, h), ...nearestSize(sizes, { w, h }) });
check("removed Lock 2x1 → 1x1", pack([tile("a", 1, 1), migrated("l", ["1x1"], 2, 1), tile("c", 1, 1)]), "alc.");
check("removed Project 1x1 → 2x1", pack([tile("a", 1, 1), migrated("p", ["2x1", "2x2", "4x1", "4x2"], 1, 1), tile("c", 1, 1)]), "appc");
const kept = ["2x1", "2x2", "4x2"];
if (sized(kept, 1, 1) !== "2x1" || sized(kept, 2, 1) !== "2x1" || sized(kept, 4, 1) !== "2x2" || sized(["1x1", "2x1"], 4, 2) !== "1x1")
  throw new Error("nearestSize");

// Download and Upload became Network: one Network tile is left, and a 1×1 grows to the smallest size.
const net = (id: string, w: number, h: number, page: Placed[]): Placed[] => [...page, tile(id, w, h)];
const renamed = renameReplaced([
  net("system-monitor/upload", 1, 1, net("system-monitor/download", 2, 2, [])),
  net("system-monitor/upload", 2, 1, []),
  net("a", 1, 1, []),
]);
same2("both on the board → one Network", renamed.map((p) => p.map((t) => t.id).join()).join("|"), "system-monitor/network||a");
same2("a lone Upload → Network", renameReplaced([net("system-monitor/upload", 1, 1, [])])[0][0].id, "system-monitor/network");
if (sized(["2x1", "2x2"], 1, 1) !== "2x1" || sized(["2x1", "2x2"], 2, 2) !== "2x2") throw new Error("network sizes");

function same2(name: string, got: string, expected: string) {
  if (got !== expected) throw new Error(`${name}: expected "${expected}", got "${got}"`);
}
const same = (name: string, got: string, expected: string) => {
  if (got !== expected) throw new Error(`${name}: expected "${expected}", got "${got}"`);
};
// A wide tile's readings: cycling a side eight times keeps exactly two, and moves only that side.
let pairNow: [Reading, Reading] = ["cpu", "memory"];
for (let i = 0; i < 8; i++) pairNow = cycle(pairNow, 1);
same("cycle keeps two", String(pairNow.length), "2");
same("cycle one side", pairNow.join(), "cpu,gpu");
same("bad pair ignored", pairOrDefault(["cpu", "cpu", "cpu"] as never, ["upload", "cpu"]).join(), "upload,cpu");
same("unknown reading ignored", pairOrDefault(["cpu", "fan"] as never, ["upload", "cpu"]).join(), "upload,cpu");

console.log("board: all checks passed");
