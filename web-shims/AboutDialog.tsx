/**
 * The web host's own About dialog.
 *
 * The upstream dialog (`src/components/about/AboutDialog.tsx`) shows the
 * desktop release, a contributors wall fed by a command the web host does not
 * serve (`app__external_api_github_contributors_get`, so it always renders the
 * "failed to load" line) and the desktop sponsor block. `vite.web.config.mts`
 * swaps the whole module for this one, which keeps `src/` byte-identical to
 * upstream.
 */
import {
    BugIcon,
    GitBranchIcon,
    GlobeIcon,
    HeartIcon,
    type LucideIcon
} from 'lucide-react';
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { openExternalLink } from '@/services/entityMediaService';
import { links } from '@/shared/constants/link';
import { useRuntimeStore } from '@/state/runtimeStore';
import { Button } from '@/ui/shadcn/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogTitle
} from '@/ui/shadcn/dialog';

import { useWebStrings } from './webStrings';

const WORDMARK_FONT_LINK_ID = 'vrcx-0-about-wordmark-font';
const WORDMARK_FONT_URL =
    'https://fonts.googleapis.com/css2?family=Jost:wght@500&text=VRCX-0&display=swap';

const PLATFORM_LABELS: Record<string, string> = {
    windows: 'Windows',
    macos: 'macOS',
    linux: 'Linux'
};

const WEB_REPOSITORY_URL = 'https://github.com/IoriMaboroshi/VRCX-0-Web';
const WEB_ISSUES_URL = `${WEB_REPOSITORY_URL}/issues`;
const WEB_LICENSE_URL = `${WEB_REPOSITORY_URL}/blob/master/LICENSE`;

type AboutActionLink = {
    key: string;
    label: string;
    href: string;
    icon: LucideIcon;
};

function ensureWordmarkFontLoaded() {
    if (document.getElementById(WORDMARK_FONT_LINK_ID)) {
        return;
    }
    const link = document.createElement('link');
    link.id = WORDMARK_FONT_LINK_ID;
    link.rel = 'stylesheet';
    link.href = WORDMARK_FONT_URL;
    document.head.appendChild(link);
}

export function AboutVrcxDialog({
    open,
    onOpenChange,
    onOpenLicenses
}: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    onOpenLicenses: () => void;
}) {
    const { t } = useTranslation();
    const strings = useWebStrings();
    const hostPlatform = useRuntimeStore(
        (state) => state.hostCapabilities.platform
    );

    useEffect(() => {
        if (open) {
            ensureWordmarkFontLoaded();
        }
    }, [open]);

    // `VRCX_0_BUILD_BADGE` is baked in at build time from the host's Cargo
    // manifest (`Web 0.2.0`); `VERSION` stays the upstream release it is based
    // on, because that version also drives the update channel and the database
    // upgrade gate.
    const webVersion = String(VRCX_0_BUILD_BADGE || '').trim();
    const upstreamVersion = String(VERSION || '').trim();
    const platformLabel = PLATFORM_LABELS[hostPlatform] || '';

    const actionLinks: AboutActionLink[] = [
        {
            key: 'web-repository',
            label: strings.aboutWebRepository,
            href: WEB_REPOSITORY_URL,
            icon: GitBranchIcon
        },
        {
            key: 'upstream-repository',
            label: strings.aboutUpstreamRepository,
            href: links.github,
            icon: GlobeIcon
        },
        {
            key: 'issues',
            label: strings.aboutIssues,
            href: WEB_ISSUES_URL,
            icon: BugIcon
        },
        {
            key: 'support-upstream',
            label: strings.aboutSupportUpstream,
            href: links.githubSponsors,
            icon: HeartIcon
        }
    ];

    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogContent
                showCloseButton={false}
                className="gap-0 px-7 pt-8 pb-6 sm:max-w-[560px]"
            >
                <div className="flex flex-col items-center text-center">
                    <DialogTitle
                        className="text-4xl leading-none font-medium tracking-normal select-none"
                        style={{ fontFamily: "'Jost', var(--font-sans)" }}
                    >
                        VRCX-0
                    </DialogTitle>
                    <DialogDescription className="mt-3 text-[13px]">
                        {strings.aboutTagline}
                    </DialogDescription>
                    <div className="text-muted-foreground mt-3 inline-flex h-6 items-center justify-center gap-2 font-sans text-xs tracking-[0.01em]">
                        {webVersion ? (
                            <span className="text-foreground/80 font-medium tabular-nums">
                                {webVersion}
                            </span>
                        ) : null}
                        {upstreamVersion ? (
                            <>
                                <span
                                    aria-hidden="true"
                                    className="bg-muted-foreground/35 size-1 rounded-full"
                                />
                                <span className="tabular-nums">
                                    {strings.aboutUpstreamVersion.replace(
                                        '{version}',
                                        upstreamVersion
                                    )}
                                </span>
                            </>
                        ) : null}
                        {platformLabel ? (
                            <>
                                <span
                                    aria-hidden="true"
                                    className="bg-muted-foreground/35 size-1 rounded-full"
                                />
                                <span>{platformLabel}</span>
                            </>
                        ) : null}
                    </div>
                </div>

                <section className="mt-5 flex flex-col items-center gap-3.5 text-center">
                    <p className="text-muted-foreground/70 mx-auto max-w-sm text-xs text-balance">
                        {strings.aboutDescription}
                    </p>
                </section>

                <div className="mt-6 flex flex-col items-center gap-3">
                    <span
                        id="about-links-title"
                        className="text-muted-foreground/60 text-[10px] font-medium tracking-[0.16em] uppercase"
                    >
                        {strings.aboutLinksTitle}
                    </span>
                    <div
                        className="flex flex-wrap justify-center gap-2"
                        role="group"
                        aria-labelledby="about-links-title"
                    >
                        {actionLinks.map(({ key, label, href, icon: Icon }) => (
                            <Button
                                key={key}
                                type="button"
                                variant="outline"
                                size="sm"
                                className="text-muted-foreground hover:text-foreground"
                                onClick={() => {
                                    openExternalLink(href);
                                }}
                            >
                                <Icon data-icon="inline-start" />
                                {label}
                            </Button>
                        ))}
                    </div>
                </div>

                <div className="mt-6 flex flex-wrap items-center justify-between gap-2 border-t pt-4">
                    <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="text-muted-foreground/70 hover:text-foreground h-7 px-2 text-[11.5px] font-medium"
                        onClick={() => {
                            openExternalLink(WEB_LICENSE_URL);
                        }}
                    >
                        {t('view.about.license_line')}
                    </Button>
                    <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="text-muted-foreground/70 hover:text-foreground h-7 px-2 text-[11.5px] font-medium"
                        onClick={onOpenLicenses}
                    >
                        {t('app_menu.open_source_licenses')}
                    </Button>
                </div>
            </DialogContent>
        </Dialog>
    );
}
