import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import esbuild from 'esbuild';

const rootDir = process.cwd();
const testsDir = path.join(rootDir, 'tests');
const tmpDir = path.join(rootDir, '.tmp-tests');

const filters = process.argv.slice(2).map((s) => s.toLowerCase());

const allFiles = fs
  .readdirSync(testsDir)
  .filter((f) => f.endsWith('.test.ts'))
  .sort();

const selected =
  filters.length > 0
    ? allFiles.filter((f) => filters.some((flt) => f.toLowerCase().includes(flt)))
    : allFiles;

if (selected.length === 0) {
  console.error(
    `No se encontraron pruebas unitarias para: ${filters.join(', ') || '(todas)'}`,
  );
  process.exit(1);
}

fs.rmSync(tmpDir, { recursive: true, force: true });
fs.mkdirSync(tmpDir, { recursive: true });

let exitCode = 1;
try {
  const outFiles = [];
  for (const file of selected) {
    const inPath = path.join(testsDir, file);
    const outPath = path.join(tmpDir, file.replace(/\.ts$/, '.mjs'));
    await esbuild.build({
      entryPoints: [inPath],
      bundle: true,
      platform: 'node',
      format: 'esm',
      outfile: outPath,
      external: ['node:*'],
      logLevel: 'error',
    });
    outFiles.push(outPath);
  }

  const res = spawnSync(
    process.execPath,
    ['--test', '--test-reporter=spec', ...outFiles],
    {
      stdio: 'inherit',
      cwd: rootDir,
    },
  );
  exitCode = res.status ?? 1;
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}

process.exit(exitCode);
