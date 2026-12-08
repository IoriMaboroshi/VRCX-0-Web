// Compares the commands served by crates/host-web against the generated
// frontend bindings, flagging name/arity mismatches and listing the commands
// the web host does not serve.
//
// The served set is the `"command" =>` arms at 8-space indent in
// crates/host-web/src/commands.rs and in every crates/host-web/src/write_*.rs
// module (those are reached through the `try_dispatch` chain in the fallback
// arm of `dispatch`).
//
// Usage (from repo root): node crates/host-web/check-args.cjs [--list-unserved]
const fs = require('fs');
const path = require('path');

const hostWebSrc = 'crates/host-web/src';
const dispatchFiles = [
    'commands.rs',
    'write_world_group.rs',
    'write_social.rs',
    'write_account.rs'
]
    .map((name) => path.join(hostWebSrc, name))
    .filter((file) => fs.existsSync(file));

const bindings = fs.readFileSync('src/platform/tauri/bindings.ts', 'utf8');
const sources = new Map(
    dispatchFiles.map((file) => [file, fs.readFileSync(file, 'utf8')])
);

const bindingArgs = new Map();
const re =
    /([A-Za-z0-9_]+):\s*\(([^)]*)\)\s*=>\s*__TAURI_INVOKE<[\s\S]*?>\(\s*'([A-Za-z0-9_]+)'(?:,\s*\{([^}]*)\})?/g;
let m;
while ((m = re.exec(bindings))) {
    const [, , , command, argBlock] = m;
    const names = (argBlock || '')
        .split(',')
        .map((part) => part.trim().split(':')[0].trim())
        .filter(Boolean);
    bindingArgs.set(command, names);
}

const armRe = /^\s{8}"([a-z0-9_]+)" =>/gm;
const served = [];
for (const [, source] of sources) {
    while ((m = armRe.exec(source))) served.push(m[1]);
}

const armBody = (command) => {
    for (const [, source] of sources) {
        const start = source.indexOf(`"${command}" =>`);
        if (start === -1) continue;
        const body = source.slice(start);
        const nextArm = body.indexOf('\n        "');
        return nextArm === -1 ? body : body.slice(0, nextArm);
    }
    return '';
};

let problems = 0;
for (const command of served) {
    const expected = bindingArgs.get(command);
    if (!expected) {
        console.log(`MISSING-IN-BINDINGS  ${command}`);
        problems++;
        continue;
    }
    const arm = armBody(command);
    const used = [
        ...arm.matchAll(/arg(?:ument)?\((?:args|&\w+),\s*"([A-Za-z0-9_]+)"\)/g)
    ].map((x) => x[1]);
    const declared = [
        ...arm.matchAll(/(?:let|const)\s+([A-Za-z0-9_]+)\s*:/g)
    ].map((x) => x[1]);
    const missing = expected.filter(
        (name) => !used.includes(name) && !declared.includes(name)
    );
    const extra = used.filter((name) => !expected.includes(name));
    if (missing.length || extra.length) {
        console.log(
            `ARG-MISMATCH  ${command}  expected=[${expected}] used=[${used}] missing=[${missing}] extra=[${extra}]`
        );
        problems++;
    }
}

const servedSet = new Set(served);
const unserved = [...bindingArgs.keys()]
    .filter((command) => !servedSet.has(command))
    .sort();
if (process.argv.includes('--list-unserved')) {
    for (const command of unserved) console.log(`UNSERVED  ${command}`);
}

console.log(
    `\nserved=${served.length} bindings=${bindingArgs.size} unserved=${unserved.length} problems=${problems}`
);
