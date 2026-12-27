import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import { spawnSync } from "node:child_process";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";
import test from "node:test";
import { assertSafePackageOutputRoot, parseBuildArguments, resolvePackageBuildResources } from "./build-desktop-package.mjs";
import { desktopRelative } from '../../../tools/desktop-root.mjs';

const root = path.resolve(fileURLToPath(new URL("../../../", import.meta.url)));

test("Desktop package build declares the shared resource budget and requires an absolute output", () => {
  const reduced = resolvePackageBuildResources({ TRACK_RESOURCE_CPU_THREADS: "2" });
  assert.deepEqual(reduced, {
    profile: "desktop-package-build",
    memoryMiB: 4096,
    cpuThreads: 2,
    locks: ["heavy-render", "cargo-target:native-track-content-desktop"],
  });
  assert.equal(resolvePackageBuildResources({ TRACK_RESOURCE_CPU_THREADS: "8" }).cpuThreads, 8);
  assert.equal(resolvePackageBuildResources({ TRACK_RESOURCE_CPU_THREADS: "0" }).cpuThreads,
    Math.max(1, Math.floor((os.availableParallelism?.() ?? os.cpus().length) / 2)));
  const defaultThreads = Math.max(1, Math.floor((os.availableParallelism?.() ?? os.cpus().length) / 2));
  assert.equal(resolvePackageBuildResources({ TRACK_RESOURCE_CPU_THREADS: "2.5" }).cpuThreads, defaultThreads);
  assert.equal(resolvePackageBuildResources({ TRACK_RESOURCE_CPU_THREADS: "2threads" }).cpuThreads, defaultThreads);
  assert.throws(() => parseBuildArguments([]), /--output-root est requis/);
  assert.throws(() => parseBuildArguments(["--output-root", "relative-output"]), /chemin absolu/);
  assert.throws(() => parseBuildArguments(["--output-root", "C:\\packages", "--output-root", "C:\\other"]), /Usage/);
  const sourceRoot = path.join(tmpdir(), "track-content-snapshot");
  assert.throws(
    () => assertSafePackageOutputRoot(path.join(sourceRoot, "tools", "package-output"), sourceRoot),
    /arbre recopié \(tools\)/,
  );
  assert.throws(
    () => assertSafePackageOutputRoot(path.join(sourceRoot, "backend", "domain", "package-output"), sourceRoot),
    /arbre recopié \(backend\/domain\)/,
  );
  assert.throws(
    () => assertSafePackageOutputRoot(path.join(sourceRoot, "native", "track-content-desktop", "resources", "package-output"), sourceRoot),
    /arbre recopié/u,
  );
  assert.equal(
    assertSafePackageOutputRoot(path.join(sourceRoot, "native", "track-content-desktop", "dist-native-test"), sourceRoot),
    path.join(sourceRoot, "native", "track-content-desktop", "dist-native-test"),
  );
  assert.throws(
    () => assertSafePackageOutputRoot(path.join(sourceRoot, "external-packages", "package-output"), sourceRoot, path.join(sourceRoot, "external-packages")),
    /arbre recopié \(runtime\)/u,
  );
  assert.deepEqual(parseBuildArguments([
    "--output-root", "C:\\packages",
    "--runtime-root", "C:\\runtime",
    "--resume-staging-root", "C:\\packages\\.staging-a1b2",
  ]), {
    OutputRoot: "C:\\packages",
    RuntimeRoot: "C:\\runtime",
    ResumeStagingRoot: "C:\\packages\\.staging-a1b2",
  });
  assert.deepEqual(parseBuildArguments(["--", "--output-root", "C:\\packages"]), {
    OutputRoot: "C:\\packages",
  });
});

test("direct package build lease verification rejects an invocation without a scheduler lease", async () => {
  const verifier = path.join(root, "native", "track-content-desktop", "packaging", "verify-package-build-lease.mjs");
  const env = { ...process.env };
  delete env.TRACK_CONTENT_RESOURCE_LEASE;
  const result = spawnSync(process.execPath, [verifier, "--cpu-threads", "1"], {
    cwd: root,
    encoding: "utf8",
    env,
    windowsHide: true,
  });
  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stderr, /Aucun bail de ressources partagé/);
});

test("PowerShell package entrypoint validates the lease before staging or Cargo", async () => {
  const script = await readFile(path.join(root, "native", "track-content-desktop", "packaging", "Build-DesktopPackage.ps1"), "utf8");
  const runner = await readFile(path.join(root, "native", "track-content-desktop", "packaging", "build-desktop-package.mjs"), "utf8");
  const verify = script.indexOf("verify-package-build-lease.mjs");
  const preservePartialArchive = script.indexOf("Move-Item -LiteralPath $archivePath");
  const stage = script.indexOf("New-Item -ItemType Directory -Path $stage");
  const cargo = script.indexOf("$cargoExitCode = Invoke-PackageProcess");
  assert.ok(verify >= 0 && preservePartialArchive > verify && stage > preservePartialArchive && cargo > stage);
  assert.match(script, /Get-Command 7z\.exe/);
  assert.match(script, /-mmt=\$cpuThreads/);
  assert.match(script, /archive-test\.stderr\.txt/);
  assert.match(script, /TimeoutSeconds 7200/);
  assert.match(script, /partial-/);
  assert.match(runner, /timeoutMs: 3 \* 60 \* 60 \* 1000/);
  assert.match(runner, /waitTimeoutMs: 3 \* 60 \* 60 \* 1000/u);
  assert.match(runner, /onResourceWaiting:/u);
  assert.match(runner, /onResourceAcquired:/u);
  assert.doesNotMatch(runner, /\bonWaiting:|\bonAcquired:/u);
  assert.match(script, /Test-PathWithinCopySource/);
  assert.ok(script.indexOf("Test-PathWithinCopySource") < script.indexOf("New-Item -ItemType Directory -Path $outputFull"));
});

test("the packaging scripts are valid PowerShell and stay pure ASCII", { skip: process.platform !== "win32" }, async () => {
  for (const name of ["Build-DesktopPackage.ps1", "Prepare-DesktopRuntime.ps1", "test-runtime-package.ps1", "Invoke-MaintenanceGate.ps1"]) {
    const file = path.join(root, "native", "track-content-desktop", "packaging", name);
    const bytes = await readFile(file);
    assert.equal(bytes.findIndex((byte) => byte > 127), -1, `${name} contient un octet non-ASCII`);
    const parsed = spawnSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command",
      "$errors = $null; [void][Management.Automation.Language.Parser]::ParseFile($env:TC_SCRIPT, [ref]$null, [ref]$errors); $errors | ForEach-Object { $_.Message }; exit $errors.Count"],
      { encoding: "utf8", windowsHide: true, env: { ...process.env, TC_SCRIPT: file } });
    assert.equal(parsed.status, 0, `${name} : ${parsed.stdout}${parsed.stderr}`);
  }
});

test("every repository file the package marks as critical exists in the sources", async () => {
  const buildScript = await readFile(path.join(root, "native", "track-content-desktop", "packaging", "Build-DesktopPackage.ps1"), "utf8");
  const block = buildScript.slice(buildScript.indexOf("$criticalFiles = @("), buildScript.indexOf("$entrypointListText ="));
  const listed = [...block.matchAll(/["']((?:tools|\$desktopRel)\/[^"']+)["']/gu)]
    .map((match) => match[1].replace("$desktopRel", desktopRelative(root)));
  assert.ok(listed.length > 40);
  for (const relativePath of listed.filter((entry) => !entry.endsWith(".exe") && !entry.endsWith(".onnx"))) {
    await assert.doesNotReject(readFile(path.join(root, relativePath)), `fichier critique absent des sources : ${relativePath}`);
  }
});

test("the package smoke runs the dossier test and installation scripts from its source snapshot", async () => {
  const buildScript = await readFile(path.join(root, "native", "track-content-desktop", "packaging", "Build-DesktopPackage.ps1"), "utf8");
  const runtimeSmoke = await readFile(path.join(root, "native", "track-content-desktop", "packaging", "test-runtime-package.ps1"), "utf8");
  assert.match(buildScript, /Join-Path \$desktopRoot 'packaging\/Install-TrackContentDesktop\.ps1'/u);
  assert.match(buildScript, /Join-Path \$desktopRoot 'packaging\/Uninstall-TrackContentDesktop\.ps1'/u);
  assert.match(buildScript, /Join-Path \$desktopRoot 'packaging\/README\.md'/u);
  assert.match(buildScript, /"\$desktopRel\/packaging\/test-project-dossier-create\.test\.mjs"/u);
  assert.match(buildScript, /'Install-TrackContentDesktop\.ps1'.*'Uninstall-TrackContentDesktop\.ps1'.*'INSTALL-README\.md'/su);
  assert.match(runtimeSmoke, /Join-Path \$installRoot "\$desktopRel\/packaging\/test-project-dossier-create\.test\.mjs"/u);
  assert.doesNotMatch(runtimeSmoke, /Join-Path \$PSScriptRoot 'test-project-dossier-create\.test\.mjs'/u);
  assert.match(runtimeSmoke, /'TRACK_CONTENT_PROJECT_ROOT'/u);
  assert.match(runtimeSmoke, /\$env:TRACK_CONTENT_PROJECT_ROOT = \$smokeProjectRoot/u);
  assert.match(buildScript, /Archive construite/u);
  assert.doesNotMatch(buildScript, /Paquet prêt/u);
});

test("the installed runtime smoke executes the native CapCut bridge policy test", async () => {
  const buildScript = await readFile(path.join(root, "native", "track-content-desktop", "packaging", "Build-DesktopPackage.ps1"), "utf8");
  const runtimeSmoke = await readFile(path.join(root, "native", "track-content-desktop", "packaging", "test-runtime-package.ps1"), "utf8");
  assert.match(buildScript, /tests\/native-script-bridge-policy\.test\.mjs/u);
  assert.match(runtimeSmoke, /tests\/native-script-bridge-policy\.test\.mjs/u);
  assert.match(runtimeSmoke, /# pass 1/u);
});

test("the runtime smoke captures expected lifecycle refusals under strict PowerShell errors", async () => {
  const runtimeSmoke = await readFile(path.join(root, "native", "track-content-desktop", "packaging", "test-runtime-package.ps1"), "utf8");
  const invocation = runtimeSmoke.indexOf("$guardOutput = & $windowsPowerShell");
  const guardStart = runtimeSmoke.lastIndexOf("$previousErrorActionPreference = $ErrorActionPreference", invocation);
  const guardEnd = runtimeSmoke.indexOf("$guardText = $guardOutput", invocation);
  assert.ok(invocation >= 0 && guardStart >= 0 && guardEnd > invocation);
  const guardInvocation = runtimeSmoke.slice(guardStart, guardEnd);
  assert.match(guardInvocation, /\$ErrorActionPreference = 'Continue'/u);
  assert.match(guardInvocation, /\$guardExitCode = \$LASTEXITCODE/u);
  assert.match(guardInvocation, /finally/u);
  assert.match(runtimeSmoke, /\$guardTextForMatch = \$guardText -replace '\[\\r\\n\]\+', ''/u);
});

test("7-Zip ZIP mode preserves hidden and nested files and passes CRC when available", async (t) => {
  const available = spawnSync("where.exe", ["7z.exe"], { encoding: "utf8", windowsHide: true });
  if (available.status !== 0 || !available.stdout.trim()) {
    t.skip("7-Zip n’est pas installé; l’assembleur utilisera son fallback tar.exe.");
    return;
  }

  const tempRoot = await mkdtemp(path.join(tmpdir(), "track-content-package-archive-"));
  const sourceRoot = path.join(tempRoot, "source");
  const archivePath = path.join(tempRoot, "probe.zip");
  await mkdir(path.join(sourceRoot, "nested"), { recursive: true });
  await writeFile(path.join(sourceRoot, ".hidden"), "hidden fixture");
  await writeFile(path.join(sourceRoot, "visible.txt"), "visible fixture");
  await writeFile(path.join(sourceRoot, "nested", "child.txt"), "nested fixture");
  try {
    const create = spawnSync("7z.exe", ["a", "-tzip", "-mx=1", "-mmt=1", archivePath, ".\\*", "-r"], {
      cwd: sourceRoot,
      encoding: "utf8",
      windowsHide: true,
    });
    assert.equal(create.status, 0, create.stderr || create.stdout);
    const verify = spawnSync("7z.exe", ["t", archivePath], { encoding: "utf8", windowsHide: true });
    assert.equal(verify.status, 0, verify.stderr || verify.stdout);
    const listing = spawnSync("7z.exe", ["l", "-ba", archivePath], { encoding: "utf8", windowsHide: true });
    assert.equal(listing.status, 0, listing.stderr || listing.stdout);
    assert.match(listing.stdout, /\s\.hidden$/m);
    assert.match(listing.stdout, /\snested[\\/]child\.txt$/m);
    assert.match(listing.stdout, /\svisible\.txt$/m);
  } finally {
    await rm(tempRoot, { recursive: true, force: true });
  }
});
