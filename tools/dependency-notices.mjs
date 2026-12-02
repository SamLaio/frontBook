import fs from 'node:fs';

const lock = JSON.parse(fs.readFileSync('package-lock.json', 'utf8'));
const packages = Object.entries(lock.packages)
  .filter(([name, entry]) => name && !entry.dev)
  .map(([name, entry]) => ({ name, version: entry.version, license: entry.license }));
process.stdout.write(JSON.stringify(packages));
