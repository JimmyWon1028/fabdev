import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { promisify } from 'node:util'

import { prepareAppRelease } from './generate-app-release-manifest.mjs'

const scriptDir = dirname(fileURLToPath(import.meta.url))
const repoRoot = resolve(scriptDir, '..')
const projectVersion = JSON.parse(await readFile(join(repoRoot, 'package.json'), 'utf8')).version
const execFileAsync = promisify(execFile)

function digest(contents) {
  return createHash('sha256').update(contents).digest('hex')
}

//2026.10.25 by codex, run macOS shell fixtures only on POSIX hosts.
test('aligns the macOS dev SDK and native compilers while preserving explicit overrides', { skip: process.platform === 'win32' }, async (context) => {
  const testRoot = await mkdtemp(join(tmpdir(), 'fabdev-dev-toolchain-'))
  context.after(async () => rm(testRoot, { force: true, recursive: true }))
  const bin = join(testRoot, 'bin')
  await mkdir(bin)
  const snapshot = 'printf "%s\\n" "${SDKROOT-}" "${CC-}" "${CXX-}" "${MACOSX_DEPLOYMENT_TARGET-}" > "$FABDEV_TEST_ENV_FILE"\nexit 87\n'
  for (const [name, contents] of Object.entries({
    rustup: 'printf "%s\\n" "$FABDEV_TEST_CARGO"\n',
    uname: 'printf "%s\\n" "$FABDEV_TEST_PLATFORM"\n',
    node: 'exit 0\n',
    cargo: snapshot,
    pnpm: snapshot,
    xcrun: 'printf "%s\\n" "$*" >> "$FABDEV_TEST_XCRUN_LOG"\ncase "$*" in\n  "--sdk macosx --show-sdk-path") printf "%s\\n" "$FABDEV_TEST_SDK" ;;\n  "--sdk macosx --find clang") printf "%s/clang\\n" "$FABDEV_TEST_TOOLCHAIN" ;;\n  "--sdk macosx --find clang++") printf "%s/clang++\\n" "$FABDEV_TEST_TOOLCHAIN" ;;\n  *) exit 1 ;;\nesac\n'
  })) {
    await writeFile(join(bin, name), `#!/bin/sh\n${contents}`, { mode: 0o755 })
  }
  const baseEnv = {
    ...process.env,
    PATH: `${bin}:${process.env.PATH}`,
    FABDEV_TEST_CARGO: join(bin, 'cargo'),
    FABDEV_TEST_SDK: join(testRoot, 'Selected Xcode.app/SDK'),
    FABDEV_TEST_TOOLCHAIN: join(testRoot, 'Selected Xcode.app/Toolchain')
  }
  for (const key of ['SDKROOT', 'CC', 'CXX', 'MACOSX_DEPLOYMENT_TARGET']) {
    delete baseEnv[key]
  }
  const cases = [
    { platform: 'Darwin', mode: 'dev', overrides: {}, expected: [
      baseEnv.FABDEV_TEST_SDK,
      `${baseEnv.FABDEV_TEST_TOOLCHAIN}/clang`,
      `${baseEnv.FABDEV_TEST_TOOLCHAIN}/clang++`,
      '13.0'
    ], xcrunCalls: 3 },
    { platform: 'Darwin', mode: 'dev', overrides: {
      SDKROOT: '/custom SDK', CC: '/custom clang', CXX: '/custom clang++',
      MACOSX_DEPLOYMENT_TARGET: '14.0'
    }, expected: ['/custom SDK', '/custom clang', '/custom clang++', '14.0'], xcrunCalls: 0 },
    { platform: 'Linux', mode: 'dev', overrides: {}, expected: ['', '', '', ''], xcrunCalls: 0 },
    { platform: 'MINGW_NT', mode: 'dev', overrides: {}, expected: ['', '', '', ''], xcrunCalls: 0 },
    { platform: 'Darwin', mode: 'build', overrides: {}, expected: ['', '', '', ''], xcrunCalls: 0 }
  ]
  for (const [index, entry] of cases.entries()) {
    const envFile = join(testRoot, `env-${index}`)
    const xcrunLog = join(testRoot, `xcrun-${index}`)
    await assert.rejects(execFileAsync('bash', [join(repoRoot, 'scripts/run-tauri.sh'), entry.mode], {
      env: { ...baseEnv, ...entry.overrides, FABDEV_TEST_PLATFORM: entry.platform,
        FABDEV_TEST_ENV_FILE: envFile, FABDEV_TEST_XCRUN_LOG: xcrunLog }
    }), (error) => error.code === 87)
    assert.deepEqual((await readFile(envFile, 'utf8')).split('\n').slice(0, 4), entry.expected)
    if (entry.xcrunCalls > 0) {
      assert.equal((await readFile(xcrunLog, 'utf8')).trim().split('\n').length, entry.xcrunCalls)
    } else {
      await assert.rejects(readFile(xcrunLog), (error) => error.code === 'ENOENT')
    }
  }
})

test('blocks Windows installation until the x64 Visual C++ Runtime is complete', async () => {
  const hooks = await readFile(
    join(repoRoot, 'apps/desktop/src-tauri/windows/installer-hooks.nsh'),
    'utf8'
  )

  assert.match(hooks, /!macro NSIS_HOOK_PREINSTALL/)
  assert.match(hooks, /VC\\Runtimes\\x64" "Installed"/)
  assert.match(hooks, /\$WINDIR\\Sysnative\\VCRUNTIME140\.dll/)
  assert.match(hooks, /\$WINDIR\\System32\\VCRUNTIME140\.dll/)
  assert.match(hooks, /https:\/\/aka\.ms\/vc14\/vc_redist\.x64\.exe/)
  assert.match(hooks, /\$\(FabDevVcRuntimeRequired\)/)
  assert.match(hooks, /\$\{Silent\}/)
  assert.match(hooks, /ExecShell "open"/)

  const preinstall = hooks.indexOf('!macro NSIS_HOOK_PREINSTALL')
  const preuninstall = hooks.indexOf('!macro NSIS_HOOK_PREUNINSTALL')
  assert.ok(preinstall >= 0 && preinstall < preuninstall)
})

test('keeps the Windows installer language and Desktop single-instance contracts', async () => {
  const windowsConfig = JSON.parse(
    await readFile(join(repoRoot, 'apps/desktop/src-tauri/tauri.windows.conf.json'), 'utf8')
  )
  const nsis = windowsConfig.bundle.windows.nsis
  assert.deepEqual(nsis.languages, ['TradChinese', 'SimpChinese', 'English'])
  assert.equal(nsis.displayLanguageSelector, true)
  assert.equal(nsis.template, 'windows/installer.nsi')

  const installer = await readFile(
    join(repoRoot, 'apps/desktop/src-tauri/windows/installer.nsi'),
    'utf8'
  )
  const passiveOption = installer.indexOf('${GetOptions} $CMDLINE "/P" $PassiveMode')
  const updateOption = installer.indexOf('${GetOptions} $CMDLINE "/UPDATE" $UpdateMode')
  const manualCondition = installer.indexOf('${If} $PassiveMode <> 1')
  const updateCondition = installer.indexOf('${AndIf} $UpdateMode <> 1')
  const clearSavedLanguage = installer.indexOf(
    'DeleteRegValue HKCU "${MANUPRODUCTKEY}" "Installer Language"'
  )
  const languageSelector = installer.indexOf('!insertmacro MUI_LANGDLL_DISPLAY')
  assert.ok(passiveOption >= 0 && passiveOption < manualCondition)
  assert.ok(updateOption >= 0 && updateOption < manualCondition)
  assert.ok(manualCondition < updateCondition)
  assert.ok(updateCondition < clearSavedLanguage)
  assert.ok(clearSavedLanguage < languageSelector)

  const hooks = await readFile(
    join(repoRoot, 'apps/desktop/src-tauri/windows/installer-hooks.nsh'),
    'utf8'
  )
  assert.match(hooks, /LANG_SIMPCHINESE/)

  const cargoManifest = await readFile(
    join(repoRoot, 'apps/desktop/src-tauri/Cargo.toml'),
    'utf8'
  )
  assert.match(
    cargoManifest,
    /\[target\.'cfg\(windows\)'\.dependencies\][\s\S]*tauri-plugin-single-instance = "2"/
  )

  const desktopSource = await readFile(
    join(repoRoot, 'apps/desktop/src-tauri/src/lib.rs'),
    'utf8'
  )
  const singleInstancePlugin = desktopSource.indexOf('tauri_plugin_single_instance::init')
  const dialogPlugin = desktopSource.indexOf('.plugin(tauri_plugin_dialog::init())')
  assert.ok(singleInstancePlugin >= 0 && singleInstancePlugin < dialogPlugin)
  assert.match(
    desktopSource,
    /tauri_plugin_single_instance::init\(\|app, _args, _cwd\| \{\s*show_main_window\(app\);/
  )

  const windowsWorkflow = await readFile(
    join(repoRoot, '.github/workflows/windows-x64.yml'),
    'utf8'
  )
  assert.match(windowsWorkflow, /Run Windows distribution contract tests[\s\S]*pnpm run test:release/)
})

test('runs Windows Rust regressions before producing either candidate or Draft installers', async () => {
  const [candidate, draft] = await Promise.all([
    readFile(join(repoRoot, '.github/workflows/windows-x64.yml'), 'utf8'),
    readFile(join(repoRoot, '.github/workflows/release-draft.yml'), 'utf8')
  ])
  const windowsDraft = draft.slice(draft.indexOf('  build-windows:'), draft.indexOf('  create-draft:'))
  for (const workflow of [candidate, windowsDraft]) {
    const testCommand = workflow.indexOf('cargo test --workspace --target x86_64-pc-windows-msvc')
    const installer = workflow.indexOf('Build unsigned NSIS installer')
    assert.ok(testCommand >= 0 && testCommand < installer)
    assert.doesNotMatch(workflow, /continue-on-error: true/)
  }
  const paths = candidate.slice(candidate.indexOf('    paths:'), candidate.indexOf('\npermissions:'))
  for (const path of ['apps/connect/**', 'helpers/windows/**', 'crates/**']) {
    assert.ok(paths.includes(`- "${path}"`), `Windows CI must run for changes to ${path}`)
  }
})

test('pins Windows CI actions to Node.js 24 compatible releases', async () => {
  const windowsWorkflow = await readFile(
    join(repoRoot, '.github/workflows/windows-x64.yml'),
    'utf8'
  )

  assert.match(
    windowsWorkflow,
    /actions\/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7\.0\.1/
  )
  assert.match(
    windowsWorkflow,
    /pnpm\/action-setup@0977fd99725f1db4007ccb2928dbb4e90d06cc86 # v6\.0\.10/
  )
  assert.match(
    windowsWorkflow,
    /actions\/setup-node@48b55a011bda9f5d6aeb4c2d9c7362e8dae4041e # v6\.4\.0/
  )
  assert.equal(
    windowsWorkflow.match(
      /actions\/upload-artifact@043fb46d1a93c77aae656e7c1c64a875d1fc6a0a # v7\.0\.1/g
    )?.length,
    1
  )
  assert.doesNotMatch(
    windowsWorkflow,
    /(?:actions\/(?:checkout|setup-node|upload-artifact)|pnpm\/action-setup)@v4/
  )
})

test('prepares canonical App-only release assets, checksums, and manifests', async (context) => {
  const testRoot = await mkdtemp(join(tmpdir(), 'fabdev-release-test-'))
  context.after(async () => rm(testRoot, { force: true, recursive: true }))

  const macContents = Buffer.from('macOS installer fixture')
  const windowsContents = Buffer.from('Windows installer fixture')
  const macSource = join(testRoot, 'input.dmg')
  const windowsSource = join(testRoot, 'input-setup.exe')
  const outputDir = join(testRoot, 'release')
  await writeFile(macSource, macContents)
  await writeFile(windowsSource, windowsContents)

  const result = await prepareAppRelease({
    repoRoot,
    version: projectVersion,
    publishedAt: '2026-08-28T12:34:56Z',
    outputDir,
    macosArm64: macSource,
    windowsX64: windowsSource
  })

  const macName = `fabDev-Community-${projectVersion}-macos-arm64.dmg`
  const windowsName = `fabDev-Community-${projectVersion}-windows-x64-setup.exe`
  const connectName = `fabDev-Connect-${projectVersion}-windows-x64.exe`
  assert.deepEqual((await readdir(outputDir)).sort(), [
    'SHA256SUMS',
    'fabdev-app-v1.json',
    'fabdev-stable-v1.json',
    macName,
    `${macName}.sha256`,
    windowsName,
    `${windowsName}.sha256`
  ].sort())

  assert.equal(await readFile(join(outputDir, macName), 'utf8'), macContents.toString())
  assert.equal(await readFile(join(outputDir, windowsName), 'utf8'), windowsContents.toString())

  const manifest = JSON.parse(await readFile(join(outputDir, 'fabdev-app-v1.json'), 'utf8'))
  const stableManifest = JSON.parse(
    await readFile(join(outputDir, 'fabdev-stable-v1.json'), 'utf8')
  )
  assert.deepEqual(stableManifest, manifest)
  assert.equal(manifest.version, projectVersion)
  assert.equal(manifest.tag, `v${projectVersion}`)
  assert.equal(manifest.publishedAt, '2026-08-28T12:34:56Z')
  assert.equal(manifest.compatibility.agentProtocolVersion, 45)
  assert.equal(manifest.artifacts.length, 2)
  assert.equal(manifest.artifacts[0].fileName, macName)
  assert.equal(manifest.artifacts[0].sha256, digest(macContents))
  assert.equal(manifest.artifacts[0].signature, null)
  assert.equal(manifest.artifacts[1].fileName, windowsName)
  assert.equal(manifest.artifacts[1].sha256, digest(windowsContents))
  assert.equal(manifest.artifacts.some((artifact) => artifact.fileName === connectName), false)

  assert.equal(
    await readFile(join(outputDir, 'SHA256SUMS'), 'utf8'),
    `${digest(macContents)}  ${macName}\n` +
      `${digest(windowsContents)}  ${windowsName}\n`
  )
  assert.equal(
    await readFile(join(outputDir, `${macName}.sha256`), 'utf8'),
    `${digest(macContents)}  ${macName}\n`
  )
  assert.equal(result.outputDir, outputDir)
})

test('rejects a release version that differs from project metadata', async (context) => {
  const testRoot = await mkdtemp(join(tmpdir(), 'fabdev-release-test-'))
  context.after(async () => rm(testRoot, { force: true, recursive: true }))
  const source = join(testRoot, 'input.dmg')
  await writeFile(source, 'fixture')

  await assert.rejects(
    prepareAppRelease({
      repoRoot,
      version: '9.9.9',
      publishedAt: '2026-08-28T12:34:56Z',
      outputDir: join(testRoot, 'release'),
      macosArm64: source
    }),
    /does not match project version/
  )
})

test('prepares Windows-first App assets without Runtime packages', async (context) => {
  const testRoot = await mkdtemp(join(tmpdir(), 'fabdev-release-windows-test-'))
  context.after(async () => rm(testRoot, { force: true, recursive: true }))
  const windowsSource = join(testRoot, 'input-setup.exe')
  const outputDir = join(testRoot, 'release')
  await writeFile(windowsSource, 'Windows installer fixture')

  const result = await prepareAppRelease({
    repoRoot,
    version: projectVersion,
    publishedAt: '2026-08-30T12:34:56Z',
    outputDir,
    windowsX64: windowsSource
  })

  assert.equal(result.manifest.artifacts.length, 1)
  assert.equal(result.manifest.artifacts[0].platform, 'windows')
  assert.equal(result.files.length, 5)
  assert.equal(result.files.some((fileName) => fileName.endsWith('.tar.gz')), false)
  assert.equal(result.files.includes('fabdev-runtime-v1.json'), false)
  assert.equal(
    result.files.some((fileName) => fileName.includes('macos')),
    false
  )
})

//2026.10.25 by codex, prevent retired Connect assets from returning through API or CLI inputs.
test('rejects retired Connect inputs without creating release output', async (context) => {
  const testRoot = await mkdtemp(join(tmpdir(), 'fabdev-release-connect-test-'))
  context.after(async () => rm(testRoot, { force: true, recursive: true }))
  const outputDir = join(testRoot, 'release')
  const options = {
    repoRoot,
    version: projectVersion,
    publishedAt: '2026-10-25T00:00:00Z',
    outputDir,
    windowsX64: join(testRoot, 'installer.exe'),
    windowsConnectX64: join(testRoot, 'connect.exe')
  }
  await assert.rejects(prepareAppRelease(options), /fabDev Connect has been retired/)
  await assert.rejects(readFile(outputDir), { code: 'ENOENT' })
  await assert.rejects(
    execFileAsync(process.execPath, [
      join(scriptDir, 'generate-app-release-manifest.mjs'),
      '--windows-connect-x64', options.windowsConnectX64,
      '--output-dir', outputDir
    ]),
    /Unknown option: --windows-connect-x64/
  )
  await assert.rejects(readFile(outputDir), { code: 'ENOENT' })
})

test('omits retired Connect build and upload steps from Windows distribution', async () => {
  for (const name of ['windows-x64.yml', 'release-draft.yml']) {
    const workflow = await readFile(join(repoRoot, '.github/workflows', name), 'utf8')
    assert.doesNotMatch(workflow, /cargo build -p fabdev-connect|fabdev-connect\.exe|fabDev-Connect-|--windows-connect-x64/)
  }
})

test('rejects Runtime package inputs from the App Release API', async (context) => {
  const testRoot = await mkdtemp(join(tmpdir(), 'fabdev-release-future-runtime-test-'))
  context.after(async () => rm(testRoot, { force: true, recursive: true }))
  const windowsSource = join(testRoot, 'input-setup.exe')
  await writeFile(windowsSource, 'Windows installer fixture')

  await assert.rejects(
    prepareAppRelease({
      repoRoot,
      version: projectVersion,
      publishedAt: '2026-09-01T12:34:56Z',
      outputDir: join(testRoot, 'release'),
      windowsX64: windowsSource,
      runtimePackageDirs: [testRoot]
    }),
    /Runtime packages must be published from the fabdev-runtimes repository/
  )
})

test('prepares a macOS ARM64 App release without online Runtime packages', async (context) => {
  const testRoot = await mkdtemp(join(tmpdir(), 'fabdev-release-macos-test-'))
  context.after(async () => rm(testRoot, { force: true, recursive: true }))
  const macSource = join(testRoot, 'input.dmg')
  const outputDir = join(testRoot, 'release')
  await writeFile(macSource, 'macOS installer fixture')

  const result = await prepareAppRelease({
    repoRoot,
    version: projectVersion,
    publishedAt: '2026-08-31T06:00:00Z',
    outputDir,
    macosArm64: macSource
  })

  assert.equal(result.manifest.artifacts.length, 1)
  assert.equal(result.manifest.artifacts[0].platform, 'macos')
  assert.equal(result.manifest.artifacts[0].architecture, 'arm64')
  assert.equal(result.files.length, 5)
  assert.equal(result.files.some((fileName) => fileName.endsWith('.tar.gz')), false)
  assert.equal(result.files.includes('fabdev-runtime-v1.json'), false)
  assert.equal(result.files.some((fileName) => fileName.includes('windows')), false)
})

test('refuses to overwrite an existing output directory', async (context) => {
  const testRoot = await mkdtemp(join(tmpdir(), 'fabdev-release-test-'))
  context.after(async () => rm(testRoot, { force: true, recursive: true }))
  const source = join(testRoot, 'input.dmg')
  const outputDir = join(testRoot, 'release')
  await writeFile(source, 'fixture')
  await mkdir(outputDir)

  await assert.rejects(
    prepareAppRelease({
      repoRoot,
      version: projectVersion,
      publishedAt: '2026-08-28T12:34:56Z',
      outputDir,
      macosArm64: source
    }),
    /Output directory already exists/
  )
})

test('keeps the Draft Release workflow manual and unable to publish', async () => {
  const workflow = (
    await readFile(join(repoRoot, '.github/workflows/release-draft.yml'), 'utf8')
  ).replaceAll('\r\n', '\n')
  const triggerStart = workflow.indexOf('\non:\n')
  const permissionsStart = workflow.indexOf('\npermissions:\n')
  const createDraftStart = workflow.indexOf('\n  create-draft:\n')

  assert.notEqual(triggerStart, -1)
  assert.notEqual(permissionsStart, -1)
  assert.notEqual(createDraftStart, -1)

  const triggerBlock = workflow.slice(triggerStart, permissionsStart)
  assert.match(triggerBlock, /\n  workflow_dispatch:\n/)
  assert.doesNotMatch(triggerBlock, /\n  (push|pull_request|schedule|release):/)

  assert.match(workflow, /CONFIRM_REPACKAGE: \$\{\{ inputs\.confirm_repackage \}\}/)
  assert.match(workflow, /CONFIRM_DRAFT: \$\{\{ inputs\.confirm_draft \}\}/)
  assert.match(workflow, /RELEASE_SCOPE: \$\{\{ inputs\.release_scope \}\}/)
  assert.match(workflow, /Release scope must be all, windows, or macos/)
  assert.doesNotMatch(workflow, /runtime_catalog_sequence|runtime_catalog_expires_at/)
  assert.match(workflow, /REPACKAGE v\$VERSION/)
  assert.match(workflow, /DRAFT v\$VERSION/)
  assert.match(workflow, /permissions:\n  contents: read/)
  assert.doesNotMatch(workflow.slice(0, createDraftStart), /contents: write/)
  assert.match(workflow.slice(createDraftStart), /permissions:\n      contents: write/)
  assert.match(workflow, /gh release create/)
  assert.match(workflow, /--draft/)
  assert.match(workflow, /--verify-tag/)
  assert.match(workflow, /--latest=false/)
  assert.match(workflow, /releases\?per_page=100/)
  assert.doesNotMatch(workflow, /releases\/tags\//)
  assert.doesNotMatch(workflow, /gh release edit|--draft=false|make_latest/)
  assert.doesNotMatch(workflow, /secrets\./)
  assert.match(workflow, /prepare-windows-runtimes\.ps1/)
  assert.match(
    workflow,
    /-ManifestPath resources\/runtime-packages\/windows-x64-bundled\.json/
  )
  assert.doesNotMatch(workflow, /build-windows-php-runtime\.ps1/)
  assert.doesNotMatch(workflow, /build-windows-runtime-packages\.sh/)
  assert.doesNotMatch(workflow, /build-macos-online-runtime-packages\.sh/)
  assert.doesNotMatch(workflow, /draft-(?:windows|macos)-online-runtimes/)
  assert.doesNotMatch(workflow, /--runtime-package-dir/)
  assert.doesNotMatch(workflow, /--runtime-(?:php|mariadb|node\d|windows|macos)/)
  assert.match(workflow, /build-macos:/)
  assert.match(
    workflow,
    /build-macos:\n[\s\S]*?if: inputs\.release_scope == 'all' \|\| inputs\.release_scope == 'macos'/
  )
  assert.match(workflow, /draft-macos-arm64/)
  assert.match(workflow, /--macos-arm64/)
  assert.match(workflow, /Generate Windows-first release assets and manifests/)
  assert.match(workflow, /if: inputs\.release_scope == 'windows'/)
  assert.match(
    workflow,
    /The unsigned Windows x64 installer is available\. The macOS installer is pending\./
  )
  assert.match(workflow, /--title "fabDev \$VERSION"/)
  assert.equal(workflow.split("printf '# fabDev %s\\n\\n'").length - 1, 3)
  assert.doesNotMatch(workflow, /printf [^\n]*Windows-first/i)
  assert.match(workflow, /Runtime Catalogs and Runtime Packages are published separately/)
  assert.match(workflow, /inputs\.release_scope == 'macos'/)
  assert.match(workflow, /Download and validate existing Windows-first Draft assets/)
  assert.match(workflow, /Existing Draft state will be verified by the write-scoped final job/)
  assert.match(workflow, /test "\$is_draft" = "true"/)
  assert.match(workflow, /test "\$is_unpublished" = "true"/)
  assert.match(workflow, /5\|7\) ;;/)
  assert.match(workflow, /Expected 5 Windows-first or 7 supplemented Draft assets/)
  assert.match(workflow, /existing-windows/)
  assert.match(workflow, /-name '\*-windows-x64\*'/)
  assert.match(workflow, /test "\$checksum_count" = "2"/)
  assert.match(workflow, /test "\$checksum_count" = "1"/)
  assert.match(workflow, /gh release download/)
  assert.match(workflow, /gh release upload/)
  assert.match(workflow, /--clobber/)
  assert.match(workflow, /-f "tag_name=\$tag"/)
  assert.match(workflow, /supplement-assets/)
  assert.match(workflow, /existing ad-hoc macOS signing only/)
  assert.match(workflow, /needs\.build-windows\.result == 'skipped'/)
  assert.doesNotMatch(workflow, /build-windows-online-runtimes/)
  assert.doesNotMatch(workflow, /xcrun\s+(?:notarytool|stapler)/)
  assert.doesNotMatch(workflow, /APPLE_(?:CERTIFICATE|SIGNING_IDENTITY|NOTARIZATION)/)
  assert.doesNotMatch(workflow, /--bin fabdev-runtime-catalog/)
  assert.match(workflow, /test ! -e fabdev-runtime-v1\.json/)
  assert.match(workflow, /expected_file_count="\$\(\(checksum_entries \* 2 \+ 3\)\)"/)

  const usesLines = workflow
    .split('\n')
    .filter((line) => /^\s+uses:/.test(line))
  assert.ok(usesLines.length > 0)
  for (const line of usesLines) {
    assert.match(line, /^\s+uses: [^@\s]+@[0-9a-f]{40}(?:\s+#.*)?$/)
  }
})

test('launches the Windows updater only after fabDev and its Agent exit', async () => {
  const desktopSource = await readFile(
    join(repoRoot, 'apps/desktop/src-tauri/src/lib.rs'),
    'utf8'
  )

  assert.match(desktopSource, /Wait-Process -Id \$ParentProcessId/)
  assert.match(desktopSource, /Get-FabDevAgentProcesses/)
  assert.match(desktopSource, /\[System\.StringComparison\]::OrdinalIgnoreCase/)
  assert.match(desktopSource, /Stop-Process -Id \$agentIds -Force -ErrorAction SilentlyContinue/)
  assert.match(desktopSource, /throw 'fabDev Agent did not exit before the update'/)
  assert.match(desktopSource, /Test-FabDevAgentFileUnlocked/)
  assert.match(desktopSource, /\[System\.IO\.FileShare\]::None/)
  assert.match(desktopSource, /throw 'fabDev Agent executable is still locked before the update'/)
  assert.match(desktopSource, /Start-Process -FilePath \$InstallerPath/)
  assert.match(desktopSource, /-ArgumentList @\('\/UPDATE', '\/P', '\/R'\)/)
  assert.match(desktopSource, /Set-Content -LiteralPath \$ReadyPath/)
  assert.match(desktopSource, /WINDOWS_UPDATE_LAUNCHER_READY_TIMEOUT/)
  assert.match(desktopSource, /"-File",/)
  assert.match(desktopSource, /\.arg\("-AgentPath"\)/)
  assert.match(desktopSource, /\.arg\(std::process::id\(\)\.to_string\(\)\)/)
})

test('keeps recoverable Windows startup errors visible and logged', async () => {
  const [desktopSource, appSource] = await Promise.all([
    readFile(join(repoRoot, 'apps/desktop/src-tauri/src/lib.rs'), 'utf8'),
    readFile(join(repoRoot, 'apps/desktop/src/App.vue'), 'utf8')
  ])

  assert.match(desktopSource, /const DESKTOP_PROCESS_LOG_FILE: &str = "desktop-process\.log"/)
  assert.match(desktopSource, /install_desktop_panic_logging\(\)/)
  assert.match(desktopSource, /if let Err\(error\) = install_bundled_windows_runtimes\(app\)/)
  assert.match(desktopSource, /if let Err\(error\) = setup_tray\(app\)/)
  assert.match(desktopSource, /app_handle\.emit\(AGENT_ERROR_EVENT, startup_errors\.join\("\\n"\)\)/)
  assert.match(desktopSource, /fn record_desktop_error\(source: String, message: String\)/)
  assert.match(appSource, /window\.addEventListener\('error', handleWindowError\)/)
  assert.match(appSource, /window\.addEventListener\('unhandledrejection', handleUnhandledRejection\)/)
})

test('wires Windows update download cancellation through the desktop command', async () => {
  const [desktopSource, updaterSource, settingsSource] = await Promise.all([
    readFile(join(repoRoot, 'apps/desktop/src-tauri/src/lib.rs'), 'utf8'),
    readFile(join(repoRoot, 'crates/updater/src/lib.rs'), 'utf8'),
    readFile(join(repoRoot, 'apps/desktop/src/views/SettingsView.vue'), 'utf8')
  ])

  assert.match(desktopSource, /fn cancel_app_update_download\(\)/)
  assert.match(desktopSource, /APP_UPDATE_DOWNLOAD_CANCEL_REQUESTED\.store\(true/)
  assert.match(desktopSource, /download_app_update_with_cancellation/)
  assert.match(updaterSource, /&is_cancelled/)
  assert.match(settingsSource, /store\.cancelAppUpdateDownload\(\)/)
  assert.match(settingsSource, /store\.appUpdateDownloading && canCancelAppUpdate/)
})

test('pins PHP 8.2.35 sources consistently for both bundled platforms and Windows online builds', async () => {
  const readManifest = async (name) => JSON.parse(
    await readFile(join(repoRoot, `resources/runtime-packages/${name}.json`), 'utf8')
  )
  const [macos, windows, online] = await Promise.all([
    readManifest('macos-arm64-bundled'),
    readManifest('windows-x64-bundled'),
    readManifest('windows-x64')
  ])
  const php82 = (manifest) => manifest.packages.filter(
    (entry) => entry.name === 'php' && entry.version.startsWith('8.2.')
  )
  for (const manifest of [macos, windows, online]) {
    assert.deepEqual(php82(manifest).map((entry) => entry.version), ['8.2.35'])
  }
  const [macPhp] = php82(macos)
  const [winPhp] = php82(windows)
  const [onlinePhp] = php82(online)
  assert.equal(macPhp.default, true)
  assert.equal(winPhp.default, true)
  assert.equal(macPhp.buildProfile, 'php-modern')
  assert.equal(macPhp.source.archiveSha256, '5737b98601fe5ab1b8c5db0c82ed3158acb9283ed3081ffe2faffb9ac81455e6')
  assert.equal(macPhp.source.verification.fingerprint, 'E60913E4DF209907D8E30D96659A97C9CF2A795A')
  assert.equal(winPhp.archiveUrl, 'https://downloads.php.net/~windows/releases/archives/php-8.2.35-nts-Win32-vs16-x64.zip')
  assert.equal(winPhp.archiveSha256, '798ffa4b9ce22a820d57048e9695df7245bf917ed067917f256942a10918a8cc')
  assert.equal(winPhp.destination, 'php/8.2.35')
  assert.equal(onlinePhp.source.archiveUrl, winPhp.archiveUrl)
  assert.equal(onlinePhp.source.archiveSha256, winPhp.archiveSha256)
  assert.match(winPhp.packageSha256, /^[0-9a-f]{64}$/)
  assert.equal(winPhp.catalogSequence, 5)
  const prepare = await readFile(join(repoRoot, 'scripts/prepare-windows-runtimes.ps1'), 'utf8')
  assert.match(prepare, /if \(\$runtime\.packageSha256 -notmatch '\^\[0-9a-f\]\{64\}\$'\) \{\s*throw/)
})

test('selects the pinned PHP 8.2.35 build profile and rejects an unverified version', { skip: process.platform === 'win32' }, async () => {
  const script = await readFile(join(repoRoot, 'scripts/build-php-runtime.sh'), 'utf8')
  const profileStart = script.indexOf('PHP_VERSION=')
  const profileEnd = script.indexOf('\nBUILD_ROOT=')
  assert.ok(profileStart > 0 && profileEnd > profileStart)
  const profile = `set -euo pipefail\n${script.slice(profileStart, profileEnd)}\nprintf '%s\\n' "$PHP_VERSION" "$PHP_SHA256" "$PHP_RELEASE_FINGERPRINT" "$PHP_BUILD_PROFILE" "$PHP_OPCACHE_MODE"`
  const env = {
    ...process.env,
    PROJECT_DIR: repoRoot,
    PHP_VERSION: '',
    PHP_SHA256: '',
    PHP_RELEASE_FINGERPRINT: '',
    FABDEV_PHP_BUILD_PROFILE: ''
  }
  const { stdout } = await execFileAsync('bash', ['-c', profile], { env })
  assert.deepEqual(stdout.trim().split('\n'), [
    '8.2.35',
    '5737b98601fe5ab1b8c5db0c82ed3158acb9283ed3081ffe2faffb9ac81455e6',
    'E60913E4DF209907D8E30D96659A97C9CF2A795A',
    'php-modern',
    'shared'
  ])
  await assert.rejects(
    execFileAsync('bash', ['-c', profile], { env: { ...env, PHP_VERSION: '8.2.999' } }),
    (error) => error.code === 1 && error.stderr.includes('Unsupported PHP version: 8.2.999')
  )
})

test('loads and verifies every Windows online PHP Runtime from the package manifest', async () => {
  const [script, manifestContents] = await Promise.all([
    readFile(join(repoRoot, 'scripts/build-windows-php-runtime.ps1'), 'utf8'),
    readFile(join(repoRoot, 'resources/runtime-packages/windows-x64.json'), 'utf8')
  ])
  const manifest = JSON.parse(manifestContents)
  const phpPackages = manifest.packages.filter((runtimePackage) => runtimePackage.name === 'php')

  assert.deepEqual(phpPackages.map((runtimePackage) => runtimePackage.version), [
    '7.4.33',
    '8.2.35',
    '8.4.27',
    '8.5.12'
  ])
  assert.equal(
    phpPackages.every(
      (runtimePackage) =>
        runtimePackage.source.verification.method === 'official-sha256' &&
        /^[0-9a-f]{64}$/.test(runtimePackage.source.archiveSha256)
    ),
    true
  )
  assert.match(script, /ConvertFrom-Json/)
  assert.match(script, /Where-Object \{ \$_\.name -eq "php" \}/)
  assert.match(script, /php-\$phpVersion-windows-x64-community\.tar\.gz/)
  assert.match(script, /ext\/php_\$gdExtension\.dll/)
  assert.match(script, /extension_loaded\('gd'\)/)
  assert.match(script, /function_exists\('imagecreatetruecolor'\)/)
  assert.match(script, /ext\/php_mysqli\.dll/)
  assert.match(script, /ext\/php_pdo_mysql\.dll/)
  assert.match(script, /extension_loaded\('mysqli'\)/)
  assert.match(script, /extension_loaded\('pdo_mysql'\)/)
  assert.match(script, /tar\.exe -tzf/)
  assert.match(script, /foreach \(\$runtime in \$phpRuntimes\)/)
  assert.doesNotMatch(script, /7\.4\.33|8\.2\.33|8\.4\.24/)
  assert.doesNotMatch(script, /mariadb|node/i)
})

test('loads bundled Windows Runtime versions and the default PHP from a manifest', async () => {
  const [script, desktopSource, manifestContents] = await Promise.all([
    readFile(join(repoRoot, 'scripts/prepare-windows-runtimes.ps1'), 'utf8'),
    readFile(join(repoRoot, 'apps/desktop/src-tauri/src/lib.rs'), 'utf8'),
    readFile(
      join(repoRoot, 'resources/runtime-packages/windows-x64-bundled.json'),
      'utf8'
    )
  ])
  const manifest = JSON.parse(manifestContents)
  const defaultPhp = manifest.packages.filter(
    (runtimePackage) => runtimePackage.name === 'php' && runtimePackage.default
  )

  assert.equal(defaultPhp.length, 1)
  assert.equal(
    manifest.packages
      .filter((runtimePackage) => runtimePackage.name === 'php')
      .every(
        (runtimePackage) =>
          /^[0-9a-f]{64}$/.test(runtimePackage.packageSha256) &&
          Number.isSafeInteger(runtimePackage.catalogSequence) &&
          runtimePackage.catalogSequence > 0
      ),
    true
  )
  assert.match(script, /ConvertFrom-Json/)
  assert.match(script, /defaultPhpVersion/)
  assert.match(script, /packageSha256/)
  assert.match(script, /catalogSequence/)
  assert.doesNotMatch(script, /7\.4\.33|8\.2\.33|1\.30\.4/)
  assert.match(desktopSource, /struct BundledWindowsRuntimeManifest/)
  assert.match(desktopSource, /default_php_version/)
  assert.match(desktopSource, /ensure_bundled_windows_runtime_receipt/)
  const windowsInstallerStart = desktopSource.indexOf('fn install_bundled_windows_runtimes')
  const windowsInstallerEnd = desktopSource.indexOf(
    '#[cfg(any(target_os = "macos", windows))]',
    windowsInstallerStart
  )
  assert.ok(windowsInstallerStart >= 0 && windowsInstallerEnd > windowsInstallerStart)
  assert.doesNotMatch(
    desktopSource.slice(windowsInstallerStart, windowsInstallerEnd),
    /version\.starts_with\("8\.2\."\)/
  )
})

test('prepares bundled macOS Runtimes and their default PHP from a manifest', async (context) => {
  const testRoot = await mkdtemp(join(tmpdir(), 'fabdev-bundled-macos-test-'))
  context.after(async () => rm(testRoot, { force: true, recursive: true }))
  const sourceRoot = join(testRoot, 'source')
  const outputRoot = join(testRoot, 'output')
  const manifestPath = join(repoRoot, 'resources/runtime-packages/macos-arm64-bundled.json')
  const manifest = JSON.parse(await readFile(manifestPath, 'utf8'))
  await mkdir(sourceRoot)

  for (const runtimePackage of manifest.packages) {
    const contents = Buffer.from(`${runtimePackage.name} ${runtimePackage.version}`)
    const stem = `${runtimePackage.name}-${runtimePackage.version}-macos-arm64-dev`
    await writeFile(join(sourceRoot, `${stem}.tar.gz`), contents)
    await writeFile(
      join(sourceRoot, `${stem}.json`),
      JSON.stringify({
        name: runtimePackage.name,
        version: runtimePackage.version,
        platform: 'macos',
        architecture: 'arm64',
        size: contents.length,
        sha256: digest(contents),
        url: `${stem}.tar.gz`
      })
    )
  }

  const prepareOptions = {
    env: {
      ...process.env,
      FABDEV_BUNDLED_RUNTIME_SOURCE: sourceRoot,
      FABDEV_BUNDLED_RUNTIME_OUTPUT: outputRoot,
      FABDEV_BUNDLED_RUNTIME_MANIFEST: manifestPath,
      FABDEV_ALLOW_CROSS_PLATFORM_RUNTIME_PREPARATION: '1'
    }
  }
  const prepare = () => execFileAsync(
    process.execPath,
    [join(repoRoot, 'scripts/prepare-bundled-runtime-assets.mjs')],
    prepareOptions
  )
  await prepare()

  const bundledManifest = JSON.parse(await readFile(join(outputRoot, 'manifest.json'), 'utf8'))
  assert.deepEqual(
    bundledManifest.packages.map(({ name, version, default: isDefault }) => [
      name,
      version,
      isDefault
    ]),
    manifest.packages.map(({ name, version, default: isDefault = false }) => [
      name,
      version,
      isDefault
    ])
  )
  assert.equal(
    bundledManifest.packages.filter(
      (runtimePackage) => runtimePackage.name === 'php' && runtimePackage.default
    ).length,
    1
  )

  const phpDescriptorPath = join(sourceRoot, 'php-8.2.35-macos-arm64-dev.json')
  const phpDescriptor = JSON.parse(await readFile(phpDescriptorPath, 'utf8'))
  await writeFile(phpDescriptorPath, JSON.stringify({ ...phpDescriptor, version: '8.2.33' }))
  await assert.rejects(prepare(), (error) =>
    error.stderr.includes('Bundled Runtime descriptor does not match php 8.2.35')
  )
  await writeFile(phpDescriptorPath, JSON.stringify({ ...phpDescriptor, sha256: '0'.repeat(64) }))
  await assert.rejects(prepare(), (error) =>
    error.stderr.includes('Bundled Runtime SHA-256 does not match')
  )
})

test('pins and prepares every macOS ARM64 online Runtime package', async () => {
  const manifest = JSON.parse(
    await readFile(join(repoRoot, 'resources/runtime-packages/macos-arm64.json'), 'utf8')
  )
  const bundledManifest = JSON.parse(
    await readFile(
      join(repoRoot, 'resources/runtime-packages/macos-arm64-bundled.json'),
      'utf8'
    )
  )
  const packageBuild = await readFile(
    join(repoRoot, 'scripts/build-macos-runtime-packages.sh'),
    'utf8'
  )
  const nodeBuild = await readFile(join(repoRoot, 'scripts/build-node-runtime.sh'), 'utf8')
  const phpBuild = await readFile(join(repoRoot, 'scripts/build-php-runtime.sh'), 'utf8')
  const mariaDbBuild = await readFile(
    join(repoRoot, 'scripts/build-mariadb-runtime.sh'),
    'utf8'
  )
  const releaseBuild = await readFile(
    join(repoRoot, 'scripts/build-macos-online-runtime-packages.sh'),
    'utf8'
  )
  const phpPackage = await readFile(join(repoRoot, 'scripts/package-php-runtime.sh'), 'utf8')
  const phpHealthCheck = await readFile(
    join(repoRoot, 'scripts/validate-php-runtime-health.sh'),
    'utf8'
  )
  const phpSiteHealthCheck = await readFile(
    join(repoRoot, 'scripts/validate-php-runtime-site.sh'),
    'utf8'
  )
  const phpOnlineFlowCheck = await readFile(
    join(repoRoot, 'scripts/validate-macos-php-online-flow.sh'),
    'utf8'
  )
  const mariaDbPackage = await readFile(
    join(repoRoot, 'scripts/package-mariadb-runtime.sh'),
    'utf8'
  )
  const mariaDbHealthCheck = await readFile(
    join(repoRoot, 'scripts/validate-mariadb-runtime-health.sh'),
    'utf8'
  )
  const nodePackage = await readFile(join(repoRoot, 'scripts/package-node-runtime.sh'), 'utf8')
  const minimumVersionCheck = await readFile(
    join(repoRoot, 'scripts/validate-macos-runtime-minimum.sh'),
    'utf8'
  )
  const dependencyBuild = await readFile(
    join(repoRoot, 'scripts/build-macos-runtime-dependencies.sh'),
    'utf8'
  )
  const dylibBundle = await readFile(
    join(repoRoot, 'scripts/bundle-macos-dylibs.sh'),
    'utf8'
  )

  assert.deepEqual(
    manifest.packages.map((runtimePackage) => [runtimePackage.name, runtimePackage.version]),
    [
      ['php', '8.5.12'],
      ['php', '8.4.27'],
      ['php', '8.2.35'],
      ['php', '7.4.33'],
      ['mariadb', '12.3.2'],
      ['node', '20.20.2'],
      ['node', '24.20.0']
    ]
  )
  assert.deepEqual(
    bundledManifest.packages.map((runtimePackage) => [
      runtimePackage.name,
      runtimePackage.version
    ]),
    [
      ['dnsmasq', '2.93'],
      ['nginx', '1.30.4'],
      ['php', '7.4.33'],
      ['php', '8.2.35']
    ]
  )
  assert.match(packageBuild, /jq -c '\.packages\[\]'/)
  assert.match(packageBuild, /version="\$\(jq -r '\.version'/)
  assert.match(packageBuild, /build_profile="\$\(jq -r '\.buildProfile/)
  assert.match(packageBuild, /NODE_VERSION="\$version"/)
  assert.match(packageBuild, /PHP_VERSION="\$version"/)
  assert.doesNotMatch(
    packageBuild,
    /7\.4\.33|8\.2\.33|8\.4\.24|8\.5\.10|12\.3\.2|20\.20\.2|24\.20\.0/
  )

  assert.match(nodeBuild, /20\.20\.2\)/)
  assert.match(nodeBuild, /466e05f3477c20dfb723054dfebffe55bc74660ee77f612166fca121dacb65b6/)
  assert.match(nodeBuild, /24\.20\.0\)/)
  assert.match(nodeBuild, /40e5607e5ecb3db9192723776da2d75d966260fc74a7a9e731c1bd67dda96bc8/)
  assert.match(phpBuild, /MACOS_TARGET="\$\{MACOSX_DEPLOYMENT_TARGET:-13\.0\}"/)
  assert.match(phpBuild, /build-macos-runtime-dependencies\.sh" php/)
  assert.match(phpBuild, /FABDEV_RUNTIME_DEPENDENCY_PREFIX/)
  assert.match(phpBuild, /--with-iconv="\$DEPENDENCY_PREFIX"/)
  assert.match(mariaDbBuild, /MACOS_TARGET="\$\{MACOSX_DEPLOYMENT_TARGET:-13\.0\}"/)
  assert.match(mariaDbBuild, /OPENSSL_USE_STATIC_LIBS=TRUE/)
  assert.match(mariaDbBuild, /PLUGIN_MROONGA=NO/)
  assert.match(mariaDbBuild, /CLIENT_PLUGIN_ZSTD=OFF/)
  assert.match(dependencyBuild, /OPENSSL_VERSION="3\.6\.3"/)
  assert.match(dependencyBuild, /--openssldir=\/etc\/ssl/)
  assert.match(dependencyBuild, /243a86649cf6f23eeb6a2ff2456e09e5d77dd9018a54d3d96b0c6bdd6ba6c7f1/)
  assert.match(dependencyBuild, /PCRE2_VERSION="10\.47"/)
  assert.match(dependencyBuild, /47fe8c99461250d42f89e6e8fdaeba9da057855d06eb7fc08d9ca03fd08d7bc7/)
  assert.match(dependencyBuild, /LIBICONV_VERSION="1\.19"/)
  assert.match(dependencyBuild, /88dd96a8c0464eca144fc791ae60cd31cd8ee78321e67397e25fc095c4a19aa6/)
  assert.match(dependencyBuild, /IMAGEMAGICK_VERSION="7\.1\.2-30"/)
  assert.match(dependencyBuild, /--with-modules=no/)
  assert.match(dependencyBuild, /macOS SDK zlib/)
  assert.match(dependencyBuild, /"\$INSTALL_PREFIX\/sbin"/)
  assert.match(dylibBundle, /Mach-O dependency is outside the Runtime and allowed prefixes/)
  assert.match(releaseBuild, /build-macos-runtime-packages\.sh/)
  assert.match(releaseBuild, /"\$PACKAGE_MANIFEST"/)
  assert.doesNotMatch(
    releaseBuild,
    /7\.4\.33|8\.2\.33|8\.4\.24|8\.5\.10|12\.3\.2|20\.20\.2|24\.20\.0/
  )
  assert.match(releaseBuild, /generate-macos/)
  assert.match(releaseBuild, /fabdev-runtime-v1\.json/)
  assert.match(releaseBuild, /pwd -P/)
  assert.doesNotMatch(releaseBuild, /gh release|--draft|--publish/)
  assert.match(phpPackage, /validate-macos-runtime-minimum\.sh/)
  assert.match(phpPackage, /FABDEV_RUNTIME_DEPENDENCY_PREFIX/)
  assert.match(phpPackage, /validate-php-runtime-health\.sh/)
  assert.match(phpHealthCheck, /stream_socket_client\("unix:\/\/"/)
  assert.match(phpHealthCheck, /"fpm-fcgi"/)
  assert.match(phpHealthCheck, /strpos\(\$headers,/)
  assert.doesNotMatch(phpHealthCheck, /str_contains/)
  assert.match(phpHealthCheck, /PHP-FPM FastCGI request passed/)
  assert.match(phpSiteHealthCheck, /fastcgi_pass unix:/)
  assert.match(phpSiteHealthCheck, /Host: \$SITE_DOMAIN/)
  assert.match(phpSiteHealthCheck, /Nginx Site HTTP passed with PHP/)
  assert.match(phpSiteHealthCheck, /PHP Runtime Site HTTP health check passed/)
  assert.match(phpOnlineFlowCheck, /FABDEV_MACOS_PHP_RUNTIME_PACKAGE/)
  assert.match(
    phpOnlineFlowCheck,
    /streams_the_real_macos_php_package_over_loopback/
  )
  assert.match(
    phpOnlineFlowCheck,
    /installs_real_macos_php_through_the_online_agent_protocol/
  )
  assert.match(mariaDbPackage, /validate-macos-runtime-minimum\.sh/)
  assert.match(mariaDbPackage, /validate-mariadb-runtime-health\.sh/)
  assert.match(mariaDbHealthCheck, /mariadb-install-db/)
  assert.match(mariaDbHealthCheck, /SELECT VERSION\(\), @@version_comment, 1 \+ 1/)
  assert.match(mariaDbHealthCheck, /mariadb-admin/)
  assert.match(nodePackage, /validate-macos-runtime-minimum\.sh/)
  assert.match(minimumVersionCheck, /vtool -show-build/)
  assert.match(minimumVersionCheck, /incompatible Mach-O minimum version declaration/)
})

test('removes every exact stale fabDev CA without requiring user data', async () => {
  const uninstaller = await readFile(
    join(repoRoot, 'distribution/macos/community/Uninstall-fabDev.command'),
    'utf8'
  )

  assert.match(uninstaller, /security find-certificate -c "\$common_name" -p "\$keychain"/)
  assert.match(uninstaller, /expected_identity="CN=\$common_name,O=fabDev"/)
  assert.match(uninstaller, /sed 's\/\^subject= \*\/\/'/)
  assert.match(uninstaller, /sed 's\/\^issuer= \*\/\/'/)
  assert.match(uninstaller, /security delete-certificate -t -Z "\$fingerprint"/)
  assert.doesNotMatch(uninstaller, /DATA_ROOT\/config\/tls\/ca\.crt/)
})

test('allows macOS updates when new and legacy app names resolve to the same bundle', async () => {
  const installer = await readFile(
    join(repoRoot, 'distribution/macos/community/Install-fabDev.command'),
    'utf8'
  )

  assert.match(
    installer,
    /\[\[ -d "\$APP_TARGET" && -d "\$LEGACY_APP_TARGET" \]\] &&\r?\n  \[\[ ! "\$APP_TARGET" -ef "\$LEGACY_APP_TARGET" \]\]/
  )
})
