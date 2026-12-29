import fs from 'node:fs';
import { parseUefnProjectLifecycleLog, type UefnProjectLifecycle } from './editorLifecycle.js';

const chunkSize = 256 * 1024;
const overlap = 64 * 1024;
let cached: { identity: string; size: number; modified: number; value: UefnProjectLifecycle; tail: Buffer } | undefined;

// Search backwards to the latest lifecycle event, even in long sessions. On
// append, verify the previous tail and rescan it for split lines and paths.
export function readEditorLog(file: string): UefnProjectLifecycle {
  const fd = fs.openSync(file, 'r');
  try {
    const stats = fs.fstatSync(fd);
    const identity = [file, stats.dev, stats.ino, stats.birthtimeMs].join(':');
    const previous = cached?.identity === identity ? cached : undefined;
    const size = stats.size;
    if (previous && size === previous.size && stats.mtimeMs === previous.modified) return previous.value;
    const read = (start: number, end: number) => {
      const bytes = Buffer.alloc(end - start);
      if (fs.readSync(fd, bytes, 0, bytes.length, start) !== bytes.length) throw new Error('UEFN log changed during discovery.');
      return bytes;
    };
    const tail = read(Math.max(0, size - overlap), size);
    const resume = previous && size > previous.size &&
      read(previous.size - previous.tail.length, previous.size).equals(previous.tail) ? previous : undefined;
    const floor = resume ? resume.size - resume.tail.length : 0;
    let end = size;
    let value: UefnProjectLifecycle;
    for (;;) {
      const start = Math.max(floor, end - chunkSize);
      const text = read(start, end).toString('utf8');
      value = parseUefnProjectLifecycleLog(text);
      if (value.openedProject || value.projectOpening || value.closedPosition >= 0 ||
          text.includes('LogInit: Running DelayedAutoRegister Phase StartOfEnginePreInit')) break;
      if (start === floor) {
        value = resume?.value ?? value;
        break;
      }
      end = start + overlap;
    }
    cached = { identity, size, modified: stats.mtimeMs, value, tail };
    return value;
  } finally {
    fs.closeSync(fd);
  }
}
