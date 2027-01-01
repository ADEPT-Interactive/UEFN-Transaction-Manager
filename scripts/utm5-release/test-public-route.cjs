const { test } = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { BRIDGE_VERSION, eligible, checkedPayload, PINS } = require('../../next/bridge/public_route.cjs')
const valid = { packaged: true, platform: 'win32', version: BRIDGE_VERSION,
  distribution: 'installed', updateStatus: 'idle', dirty: false, stopping: false,
  testing: false, reviewActive: false }

test('Only the compatible packaged Windows bridge may offer migration', () => {
  assert.equal(eligible(valid), true)
  for (const patch of [{packaged:false}, {platform:'linux'}, {version:'4.6.1'},
    {version:'5.0.0'}, {distribution:'other'}, {dirty:true}, {stopping:true},
    {testing:true}, {reviewActive:true}]) assert.equal(eligible({...valid,...patch}), false)
  for (const updateStatus of ['checking','available','downloading','downloaded','unknown'])
    assert.equal(eligible({...valid,updateStatus}), false)
  assert.equal(eligible({...valid,distribution:'portable',updateStatus:'up-to-date'}), true)
})
test('Installed and portable pins differ; invalid paths or arbitrary manifests cannot start a review', () => {
  assert.notEqual(PINS['windows-installed'], PINS['windows-portable'])
  const dir = fs.mkdtempSync(path.join(os.tmpdir(),'utm-public-route-'))
  try {
    const exe = path.join(dir,'UEFN Transaction Manager.exe')
    assert.equal(checkedPayload('relative.exe','installed'),null)
    assert.equal(checkedPayload(exe,'unknown'),null)
    assert.equal(checkedPayload(exe,'installed'),null)
    fs.mkdirSync(path.join(dir,'native'))
    fs.writeFileSync(path.join(dir,'native','native.json'),'{}')
    assert.equal(checkedPayload(exe,'installed'),null)
    assert.equal(checkedPayload(exe,'portable'),null)
  } finally {
    // Only the two known paths in the newly created ephemeral test directory.
    fs.unlinkSync(path.join(dir,'native','native.json'))
    fs.rmdirSync(path.join(dir,'native'))
    fs.rmdirSync(dir)
  }
})
