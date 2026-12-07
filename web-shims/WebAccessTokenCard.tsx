/**
 * Settings card for the web host's access token.
 *
 * The host protects `/api/*` and `/media/*` with a shared bearer token. The
 * startup overlay in `token.ts` asks for it once; this card rotates it on the
 * host and mirrors the new value into this browser. When the host runs without
 * a token the card only reports that, since there is nothing to set.
 */
import { useEffect, useState } from 'react';

import { SettingsCard } from '@/components/layout/SettingsCard';
import { Badge } from '@/ui/shadcn/badge';
import { Button } from '@/ui/shadcn/button';
import {
    Field,
    FieldContent,
    FieldDescription,
    FieldError,
    FieldLabel
} from '@/ui/shadcn/field';
import { Input } from '@/ui/shadcn/input';

import {
    adoptToken,
    currentToken,
    forgetToken,
    isPlausibleToken,
    isHostOpen,
    resetHostProbe
} from './token';
import { useWebStrings } from './webStrings';

/** Handled by the host itself, not by `commands::dispatch`. */
const ROTATE_TOKEN_COMMAND = 'web__rotate_token';

const MASKED = '••••••••••••';

function maskToken(token: string): string {
    return `${MASKED}${token.slice(-4)}`;
}

export function WebAccessTokenCard() {
    const strings = useWebStrings();
    const [stored, setStored] = useState(() => currentToken());
    const [hostOpen, setHostOpen] = useState(false);
    const [draft, setDraft] = useState('');
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const [notice, setNotice] = useState<string | null>(null);

    useEffect(() => {
        let cancelled = false;
        void isHostOpen().then((open) => {
            if (!cancelled) {
                setHostOpen(open);
            }
        });
        return () => {
            cancelled = true;
        };
    }, []);

    function failureMessage(status: number): string {
        return status === 401 ? strings.rejected : strings.unreachable;
    }

    async function save() {
        const value = draft.trim();
        if (!isPlausibleToken(value)) {
            setNotice(null);
            setError(strings.invalidChars);
            return;
        }
        setBusy(true);
        setError(null);
        setNotice(null);
        try {
            // Authenticated with the token in use right now; the host swaps in
            // the new one for every request after this.
            const response = await fetch('/api/command', {
                method: 'POST',
                headers: {
                    'content-type': 'application/json',
                    ...(stored ? { authorization: `Bearer ${stored}` } : {})
                },
                body: JSON.stringify({
                    command: ROTATE_TOKEN_COMMAND,
                    args: { token: value }
                }),
                credentials: 'same-origin'
            });
            if (!response.ok) {
                setError(failureMessage(response.status));
                return;
            }
            // The host saves a rotation back to its token file when it has one.
            // Without it the new token works now but a restart reverts it, so
            // say so instead of reporting a plain success.
            const body = (await response.json().catch(() => null)) as {
                persisted?: unknown;
            } | null;
            const persisted = body?.persisted !== false;
            adoptToken(value);
            setStored(value);
            setHostOpen(false);
            resetHostProbe();
            setDraft('');
            setNotice(persisted ? strings.saved : strings.notPersisted);
        } catch {
            setError(strings.unreachable);
        } finally {
            setBusy(false);
        }
    }

    function clear() {
        forgetToken();
        setStored(null);
        setDraft('');
        setError(null);
        setNotice(strings.cleared);
    }

    return (
        <SettingsCard
            cardId="system.web-access-token"
            title={strings.cardTitle}
            description={strings.cardDescription}
        >
            <Field>
                <FieldContent>
                    <FieldLabel>{strings.currentLabel}</FieldLabel>
                    <FieldDescription>
                        {strings.currentDescription}
                    </FieldDescription>
                </FieldContent>
                <div className="flex items-center gap-2 lg:justify-end">
                    {stored ? (
                        <Badge variant="outline" className="font-mono">
                            {maskToken(stored)}
                        </Badge>
                    ) : (
                        <Badge variant="outline">{strings.notSet}</Badge>
                    )}
                </div>
            </Field>
            {hostOpen ? (
                <Field>
                    <FieldContent>
                        <FieldLabel>{strings.hostAuthLabel}</FieldLabel>
                        <FieldDescription>
                            {strings.hostAuthDescription}
                        </FieldDescription>
                    </FieldContent>
                    <div className="flex items-center gap-2 lg:justify-end">
                        <Badge variant="outline">{strings.hostAuthOpen}</Badge>
                    </div>
                </Field>
            ) : (
                <Field>
                    <FieldContent>
                        <FieldLabel htmlFor="web-access-token-input">
                            {strings.newLabel}
                        </FieldLabel>
                        <FieldDescription>
                            {strings.newDescription}
                        </FieldDescription>
                        {error ? <FieldError>{error}</FieldError> : null}
                        {notice ? (
                            <FieldDescription>{notice}</FieldDescription>
                        ) : null}
                    </FieldContent>
                    <div className="flex flex-col gap-2 sm:flex-row lg:justify-end">
                        <Input
                            id="web-access-token-input"
                            type="password"
                            value={draft}
                            autoComplete="off"
                            spellCheck={false}
                            disabled={busy}
                            onChange={(event) => setDraft(event.target.value)}
                            className="font-mono sm:w-56"
                        />
                        <div className="flex gap-2">
                            <Button
                                type="button"
                                size="sm"
                                disabled={busy || !draft.trim()}
                                onClick={() => {
                                    void save();
                                }}
                            >
                                {busy ? strings.checking : strings.save}
                            </Button>
                            <Button
                                type="button"
                                variant="outline"
                                size="sm"
                                disabled={busy || !stored}
                                onClick={clear}
                            >
                                {strings.clear}
                            </Button>
                        </div>
                    </div>
                </Field>
            )}
        </SettingsCard>
    );
}
