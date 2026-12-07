/**
 * Browser stand-in for `@tauri-apps/plugin-fs`.
 *
 * Only the two small JSON caches the frontend keeps under `AppCache`
 * (navigation state, quick-search history) are backed here, with
 * `localStorage`. Anything that needs a real host path fails: a browser
 * cannot give the backend a path to read.
 */

const NAMESPACE = 'vrcx0.web.fs:';

export const BaseDirectory = {
    AppCache: 'AppCache',
    AppConfig: 'AppConfig',
    AppData: 'AppData',
    AppLocalData: 'AppLocalData'
} as const;

export interface FileInfo {
    isFile: boolean;
    isDirectory: boolean;
    size: number;
}

function storageKey(path: string): string {
    return `${NAMESPACE}${path}`;
}

export async function mkdir(): Promise<void> {
    // `localStorage` is flat; there are no directories to create.
}

export async function readTextFile(path: string): Promise<string> {
    const contents = window.localStorage.getItem(storageKey(path));
    if (contents === null) {
        throw new Error(`File not found: ${path}`);
    }
    return contents;
}

export async function writeTextFile(
    path: string,
    contents: string
): Promise<void> {
    window.localStorage.setItem(storageKey(path), contents);
}

export async function readFile(path: string): Promise<Uint8Array> {
    throw new Error(
        `Reading a host file is not available in a browser: ${path}`
    );
}

export async function stat(path: string): Promise<FileInfo> {
    throw new Error(
        `Inspecting a host file is not available in a browser: ${path}`
    );
}
