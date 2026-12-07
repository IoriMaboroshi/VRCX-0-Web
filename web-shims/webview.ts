/**
 * Browser stand-in for `@tauri-apps/api/webview`.
 *
 * Drag and drop of local files cannot work in a browser: there is no host
 * file system path to hand to the backend, so the subscription succeeds and
 * simply never fires.
 */

export type DragDropEvent =
    | { type: 'enter'; paths: string[] }
    | { type: 'over'; paths: string[]; position: { x: number; y: number } }
    | { type: 'drop'; paths: string[] }
    | { type: 'leave'; paths: string[] };

export interface DragDropPayload {
    payload: DragDropEvent;
}

export interface Webview {
    onDragDropEvent(
        handler: (event: DragDropPayload) => void
    ): Promise<() => void>;
}

export function getCurrentWebview(): Webview {
    return {
        onDragDropEvent: () => Promise.resolve(() => undefined)
    };
}
