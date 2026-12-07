// Compares the commands served by crates/host-web/src/commands.rs against the
// generated frontend bindings, flagging name/arity mismatches.
// Usage (from repo root): node crates/host-web/check-args.js
const fs = require('fs');

const bindings = fs.readFileSync('src/platform/tauri/bindings.ts', 'utf8');
const dispatch = fs.readFileSync('crates/host-web/src/commands.rs', 'utf8');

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

const served = [];
const armRe = /^\s{8}"([a-z0-9_]+)" =>/gm;
while ((m = armRe.exec(dispatch))) served.push(m[1]);

let problems = 0;
for (const command of served) {
    const expected = bindingArgs.get(command);
    if (!expected) {
        console.log(`MISSING-IN-BINDINGS  ${command}`);
        problems++;
        continue;
    }
    const body = dispatch.slice(dispatch.indexOf(`"${command}" =>`));
    const nextArm = body.indexOf('\n        "');
    const arm = nextArm === -1 ? body : body.slice(0, nextArm);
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
console.log(
    `\nserved=${served.length} bindings=${bindingArgs.size} problems=${problems}`
);
