#!/usr/bin/env node
// Deterministic QA of a rendered video: one short report and one contact sheet with the safe zones drawn on it.
//
//   node video-qa.mjs --input <video.mp4> [--format 9:16|16:9|1:1] [--out-sheet contact-sheet.png] [--target-lufs -14] [--json]
//
// Exit codes: 0 PASS or WARN, 1 FAIL, 2 wrong usage or unreadable video, 3 ffmpeg or ffprobe missing.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const USAGE =
  'Usage: node video-qa.mjs --input <video.mp4> [--format 9:16|16:9|1:1] [--out-sheet contact-sheet.png] [--target-lufs -14] [--json]';
const VALUE_FLAGS = new Set(['--input', '--format', '--out-sheet', '--target-lufs']);

// `zones`: share of the frame that native UI or the title-safe margin takes from each side.
export const FORMATS = {
  '9:16': { ratio: 9 / 16, cell: [270, 480], zones: { top: 0.14, right: 0.15, bottom: 0.25, left: 0 } },
  '16:9': { ratio: 16 / 9, cell: [480, 270], zones: { top: 0.05, right: 0.05, bottom: 0.05, left: 0.05 } },
  '1:1': { ratio: 1, cell: [360, 360], zones: { top: 0.05, right: 0.05, bottom: 0.05, left: 0.05 } },
};

const LIMITS = {
  aspectTolerance: 0.01,
  minShortSide: 1080,
  minFps: 23.9,
  maxFps: 60.1,
  lufsPass: 1,
  lufsWarn: 3,
  truePeakPass: -1,
  truePeakWarn: 0,
  syncPassSec: 0.1,
  syncWarnSec: 0.5,
  blackMinSec: 0.3,
  finalFadeSec: 1,
  silenceMinSec: 1.5,
};

class QaError extends Error {
  constructor(message, code) {
    super(message);
    this.code = code;
  }
}

const round = (n, digits = 2) => (Number.isFinite(n) ? Number(n.toFixed(digits)) : null);

export function parseArgs(argv) {
  const opts = { input: null, format: null, outSheet: 'contact-sheet.png', targetLufs: -14, json: false };
  for (let i = 0; i < argv.length; i += 1) {
    const [flag, inline] = argv[i].startsWith('--') && argv[i].includes('=') ? argv[i].split(/=(.*)/s) : [argv[i]];
    if (flag === '--json') {
      opts.json = true;
      continue;
    }
    if (!VALUE_FLAGS.has(flag)) throw new QaError(`Unknown argument: ${argv[i]}\n${USAGE}`, 2);
    const value = inline ?? argv[(i += 1)];
    if (!value || value.startsWith('--')) throw new QaError(`${flag} needs a value.\n${USAGE}`, 2);
    if (flag === '--input') opts.input = value;
    if (flag === '--format') opts.format = value;
    if (flag === '--out-sheet') opts.outSheet = value;
    if (flag === '--target-lufs') opts.targetLufs = Number(value);
  }
  if (!opts.input) throw new QaError(`--input is required.\n${USAGE}`, 2);
  if (opts.format && !Object.hasOwn(FORMATS, opts.format)) throw new QaError(`Unknown format: ${opts.format}. Use ${Object.keys(FORMATS).join(', ')}.`, 2);
  if (!(opts.targetLufs >= -70 && opts.targetLufs <= 0)) throw new QaError('--target-lufs must be a number between -70 and 0.', 2);
  if (path.extname(opts.outSheet).toLowerCase() !== '.png') throw new QaError('--out-sheet must be a .png file.', 2);
  return opts;
}

function rational(text) {
  const [a, b = '1'] = String(text ?? '').split(/[/:]/);
  const n = Number(a) / Number(b);
  return Number.isFinite(n) && n > 0 ? n : null;
}

function streamDuration(stream, format) {
  const direct = Number(stream.duration);
  if (direct > 0) return direct;
  // Matroska and WebM keep it as a tag: "00:00:03.021000000".
  const tag = String(stream.tags?.DURATION ?? '').match(/^(\d+):(\d+):([\d.]+)$/);
  if (tag) return Number(tag[1]) * 3600 + Number(tag[2]) * 60 + Number(tag[3]);
  return Number(format?.duration) || null;
}

/** Metadata from the JSON of `ffprobe -show_format -show_streams`. */
export function parseProbe(json) {
  const streams = json.streams || [];
  const video = streams.find((s) => s.codec_type === 'video' && !s.disposition?.attached_pic);
  if (!video) return null;
  const audio = streams.find((s) => s.codec_type === 'audio');
  const rotation = Number(video.side_data_list?.find((d) => d.rotation !== undefined)?.rotation ?? video.tags?.rotate ?? 0);
  // What the viewer sees: non-square pixels stretched and phone rotation applied.
  let width = Math.round(video.width * (rational(video.sample_aspect_ratio) || 1));
  let height = video.height;
  if (Math.abs(rotation) % 180 === 90) [width, height] = [height, width];
  const fps = rational(video.avg_frame_rate) || rational(video.r_frame_rate);
  const nominal = rational(video.r_frame_rate);
  return {
    width,
    height,
    aspect: round(width / height, 4),
    fps: round(fps, 3),
    variableFps: Boolean(fps && nominal && Math.abs(fps - nominal) / nominal > 0.01),
    videoCodec: video.codec_name ?? null,
    pixelFormat: video.pix_fmt ?? null,
    videoDurationSec: round(streamDuration(video, json.format), 3),
    audioCodec: audio?.codec_name ?? null,
    audioDurationSec: audio ? round(streamDuration(audio, json.format), 3) : null,
  };
}

export function inferFormat(aspect) {
  const distance = (name) => Math.abs(Math.log(aspect / FORMATS[name].ratio));
  return Object.keys(FORMATS).sort((a, b) => distance(a) - distance(b))[0];
}

/** Integrated loudness and true peak from the summary that `ebur128=peak=true` prints at the end. */
export function parseLoudness(log) {
  const summary = log.slice(Math.max(0, log.lastIndexOf('Summary:')));
  const read = (pattern) => {
    const value = summary.match(pattern)?.[1];
    if (value === undefined) return null;
    return value === '-inf' ? -Infinity : Number(value);
  };
  return { integratedLufs: read(/\bI:\s+(-?[\d.]+|-inf)\s+LUFS/), truePeakDbtp: read(/\bPeak:\s+(-?[\d.]+|-inf)\s+dBFS/) };
}

export function parseBlack(log) {
  return [...log.matchAll(/black_start:([\d.]+)\s+black_end:([\d.]+)/g)].map((m) => ({ startSec: round(Number(m[1])), endSec: round(Number(m[2])) }));
}

/** A silence that reaches the end of the file may have no `silence_end`. */
export function parseSilence(log, durationSec) {
  const found = [];
  for (const [, kind, value] of log.matchAll(/silence_(start|end):\s*(-?[\d.]+)/g)) {
    if (kind === 'start') found.push({ startSec: round(Math.max(0, Number(value))), endSec: round(durationSec) });
    else if (found.length > 0) found.at(-1).endSec = round(Number(value));
  }
  return found;
}

/** Rectangles of a w x h frame where text must not go. They do not overlap, so the tint is even. */
export function safeZones(format, w, h) {
  const { top, right, bottom, left } = FORMATS[format].zones;
  const [t, r, b, l] = [Math.round(h * top), Math.round(w * right), Math.round(h * bottom), Math.round(w * left)];
  const rects = [
    { side: 'top', x: 0, y: 0, w, h: t },
    { side: 'bottom', x: 0, y: h - b, w, h: b },
    { side: 'left', x: 0, y: t, w: l, h: h - t - b },
    { side: 'right', x: w - r, y: t, w: r, h: h - t - b },
  ];
  return rects.filter((z) => z.w > 0 && z.h > 0);
}

/** Times of the 9 or 12 frames, first and last included. The last stays a few frames before the end. */
export function sheetTimes(durationSec, fps = 30) {
  const count = durationSec < 20 ? 9 : 12;
  const last = Math.max(0, durationSec - Math.max(0.2, 3 / (fps || 30)));
  return Array.from({ length: count }, (_, i) => round((last * i) / (count - 1), 3));
}

export function sheetArgs(input, output, format, times) {
  const [w, h] = FORMATS[format].cell;
  const cols = times.length === 12 && format !== '16:9' ? 4 : 3;
  const boxes = safeZones(format, w, h).map((z) => `drawbox=x=${z.x}:y=${z.y}:w=${z.w}:h=${z.h}:color=red@0.35:t=fill`);
  const cell = [
    'trim=end_frame=1', 'setpts=PTS-STARTPTS', `scale=${w}:${h}:force_original_aspect_ratio=decrease`,
    `pad=${w}:${h}:(ow-iw)/2:(oh-ih)/2`, 'setsar=1', 'format=yuv420p', ...boxes,
  ].join(',');
  const graph = times.map((_, i) => `[${i}:v:0]${cell}[c${i}]`);
  const labels = times.map((_, i) => `[c${i}]`).join('');
  graph.push(`${labels}concat=n=${times.length}:v=1:a=0,tile=${cols}x${times.length / cols}:padding=6:margin=6:color=white[sheet]`);
  const inputs = times.flatMap((t) => ['-ss', String(t), '-i', input]);
  return ['-hide_banner', '-loglevel', 'error', '-nostdin', '-y', ...inputs, '-filter_complex', graph.join(';'), '-map', '[sheet]', '-frames:v', '1', output];
}

const seconds = (list) => list.reduce((sum, s) => sum + (s.endSec - s.startSec), 0);
const ranges = (list) => list.map((s) => `${s.startSec}-${s.endSec} s`).join(', ');
const grade = (pass, warn) => (pass ? 'PASS' : warn ? 'WARN' : 'FAIL');

/** Turns the measurements into checks. The worst check is the result. */
export function evaluate({ meta, format, loudness, black, silence, targetLufs }) {
  const checks = [];
  const add = (name, status, detail) => checks.push({ name, status, detail });
  const L = LIMITS;

  const off = Math.abs(meta.width / meta.height / FORMATS[format].ratio - 1);
  const small = Math.min(meta.width, meta.height) < L.minShortSide;
  add('resolution', off > L.aspectTolerance ? 'FAIL' : grade(!small, true),
    `${meta.width}x${meta.height}${off > L.aspectTolerance ? ` is not ${format}` : small ? `, short side below ${L.minShortSide}` : ''}`);

  const fpsOk = meta.fps >= L.minFps && meta.fps <= L.maxFps && !meta.variableFps;
  add('fps', grade(fpsOk, true), `${meta.fps}${meta.variableFps ? ' (variable)' : ''}`);

  if (!meta.audioCodec) {
    add('audio', 'FAIL', 'no audio stream');
  } else {
    const drift = Math.abs(meta.videoDurationSec - meta.audioDurationSec);
    add('avSync', grade(drift <= L.syncPassSec, drift <= L.syncWarnSec), `video ${meta.videoDurationSec} s, audio ${meta.audioDurationSec} s`);
    const { integratedLufs: lufs, truePeakDbtp: peak } = loudness;
    const gap = lufs === null ? Infinity : Math.abs(lufs - targetLufs);
    add('loudness', grade(gap <= L.lufsPass, gap <= L.lufsWarn), `${lufs ?? 'not measured'} LUFS, target ${targetLufs}`);
    add('truePeak', peak === null ? 'FAIL' : grade(peak <= L.truePeakPass, peak <= L.truePeakWarn), `${peak ?? 'not measured'} dBTP, limit ${L.truePeakPass}`);
    add('silence', grade(silence.length === 0, true), silence.length ? ranges(silence) : `none over ${L.silenceMinSec} s`);
  }

  // A short fade to black that ends the video is normal; anywhere else black frames are suspicious.
  const isFinalFade = (s) => s.endSec >= meta.videoDurationSec - 0.1 && s.endSec - s.startSec <= L.finalFadeSec;
  const unexpected = black.filter((s) => !isFinalFade(s));
  add('blackFrames', grade(unexpected.length === 0, seconds(unexpected) < meta.videoDurationSec / 2),
    unexpected.length ? ranges(unexpected) : 'none unexpected');

  return { status: worst(checks), checks };
}

const worst = (checks) => ['FAIL', 'WARN'].find((s) => checks.some((c) => c.status === s)) || 'PASS';

function run(tool, args) {
  const res = spawnSync(tool, args, { encoding: 'utf8', windowsHide: true, maxBuffer: 64 * 1024 * 1024 });
  if (res.error?.code === 'ENOENT') {
    throw new QaError(`${tool} is not in PATH. Install FFmpeg (it includes ffprobe) and run again. QA was not done.`, 3);
  }
  if (res.error) throw new QaError(`${tool} could not run: ${res.error.message}`, 2);
  if (res.status !== 0) {
    throw new QaError(`${tool} failed: ${res.stderr.trim().split(/\r?\n/).slice(-3).join(' | ') || `exit ${res.status}`}`, 2);
  }
  return res;
}

export function inspectVideo(opts) {
  for (const tool of ['ffmpeg', 'ffprobe']) run(tool, ['-version']);
  const input = path.resolve(opts.input);
  const output = path.resolve(opts.outSheet);
  if (!fs.statSync(input, { throwIfNoEntry: false })?.isFile()) throw new QaError(`Input not found: ${opts.input}`, 2);

  const probe = run('ffprobe', ['-v', 'error', '-print_format', 'json', '-show_format', '-show_streams', input]);
  const meta = parseProbe(JSON.parse(probe.stdout));
  if (!meta) throw new QaError(`No video stream in ${opts.input}`, 2);
  if (!meta.videoDurationSec) throw new QaError(`Unknown duration in ${opts.input}`, 2);
  const format = opts.format || inferFormat(meta.aspect);

  // One decode for the four measurements.
  const audio = meta.audioCodec
    ? ['-map', '0:a:0', '-af', `silencedetect=noise=-50dB:d=${LIMITS.silenceMinSec},ebur128=peak=true:framelog=verbose`]
    : [];
  const args = ['-hide_banner', '-nostats', '-nostdin', '-i', input, '-map', '0:v:0', '-vf', `blackdetect=d=${LIMITS.blackMinSec}:pix_th=0.10`];
  const log = run('ffmpeg', [...args, ...audio, '-f', 'null', '-']).stderr;

  const measured = {
    loudness: parseLoudness(log),
    black: parseBlack(log),
    silence: parseSilence(log, meta.audioDurationSec),
  };
  const { checks } = evaluate({ meta, format, targetLufs: opts.targetLufs, ...measured });

  const times = sheetTimes(meta.videoDurationSec, meta.fps);
  fs.mkdirSync(path.dirname(output), { recursive: true });
  run('ffmpeg', sheetArgs(input, output, format, times));
  const made = (fs.statSync(output, { throwIfNoEntry: false })?.size || 0) > 0;
  checks.push({ name: 'contactSheet', status: made ? 'PASS' : 'FAIL', detail: made ? `${times.length} frames` : 'not created' });

  return {
    status: worst(checks),
    input: opts.input,
    format,
    metrics: {
      ...meta,
      integratedLufs: round(measured.loudness.integratedLufs, 1),
      truePeakDbtp: round(measured.loudness.truePeakDbtp, 1),
      black: measured.black,
      silence: measured.silence,
    },
    checks,
    contactSheet: made ? { path: output, frameTimesSec: times } : null,
  };
}

export function main(argv) {
  const json = argv.includes('--json');
  try {
    const report = inspectVideo(parseArgs(argv));
    if (json) {
      console.log(JSON.stringify(report, null, 2));
    } else {
      console.log(`${report.status} ${report.input} (${report.format})`);
      for (const c of report.checks) console.log(`  ${c.status}  ${c.name}: ${c.detail}`);
      if (report.contactSheet) console.log(`  Sheet: ${report.contactSheet.path}, frames at ${report.contactSheet.frameTimesSec.join(', ')} s`);
    }
    return report.status === 'FAIL' ? 1 : 0;
  } catch (err) {
    if (!(err instanceof QaError)) throw err;
    if (json) console.log(JSON.stringify({ status: 'ERROR', error: err.message }));
    else console.error(`video-qa: ${err.message}`);
    return err.code;
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = main(process.argv.slice(2));
}
