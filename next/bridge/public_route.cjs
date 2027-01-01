// Production bridge input gate, separate from assemble.py's private fixture.
// Do not use the user-writable manifest itself as the trust root.
const fs = require('node:fs')
const path = require('node:path')
const { createHash } = require('node:crypto')
const { verifyPayload } = require('./payload.cjs')
const PINS = Object.freeze({
  'windows-installed': '7c7b9ecb998bfb81f90f4e7b7f31034acbba0aea593a8127c1292835f4dc832d',
  'windows-portable': '26fdfabba7b0f7a9ca1933699d3a20751e68b6030c6ffd2881fe95423c3b32de',
})
const BRIDGE_VERSION = '4.7.0'
const digest = data => createHash('sha256').update(data).digest('hex')
const activeUpdate = new Set(['checking', 'available', 'downloading', 'downloaded'])

// Called by the packaged main process only. No update/install or project writes.
function eligible({ packaged, platform, version, distribution, updateStatus,
                    dirty, stopping, testing, reviewActive }) {
  return packaged === true && platform === 'win32' && version === BRIDGE_VERSION &&
    ['installed', 'portable'].includes(distribution) &&
    ['idle', 'up-to-date', 'error'].includes(updateStatus) &&
    !activeUpdate.has(updateStatus) && !dirty && !stopping && !testing && !reviewActive
}

function checkedPayload(executable, distribution) {
  if (!['installed', 'portable'].includes(distribution) ||
      typeof executable !== 'string' || !path.isAbsolute(executable)) return null
  try {
    const root = path.join(path.dirname(executable), 'native')
    if (!fs.lstatSync(root).isDirectory() || fs.lstatSync(root).isSymbolicLink() ||
        fs.realpathSync.native(root) !== path.resolve(root)) return null
    const lane = 'windows-' + distribution
    const pin = PINS[lane]
    const file = path.join(root, 'native.json')
    const info = fs.lstatSync(file)
    if (!info.isFile() || info.nlink !== 1 || info.size > 16384) return null
    const raw = fs.readFileSync(file)
    if (digest(raw) !== pin) return null
    const record = JSON.parse(raw)
    if (record.format !== 'utm.native.2' || record.lane !== lane ||
        record.arch !== 'x86_64' || record.version !== '5.0.0') return null
    verifyPayload(root, record)
    return { lane, pin }
  } catch { return null }
}

module.exports = { BRIDGE_VERSION, PINS, eligible, checkedPayload }
