import type { ScanFailure, ScanStatus, SnapshotKind } from '@/api/types'

export default {
    scans: {
        title: 'Scans',
        subtitle: 'Every stored scan of one auction house of the ruleset, newest first.',
        started: 'Started',
        kind: 'Kind',
        status: 'Status',
        listings: 'Listings',
        skipped: 'Skipped',
        published: 'Published by source',
        error: 'Error',
        faction: 'Auction house',
        empty: 'No scans stored for this auction house yet.',
        kinds: {
            items: 'Items',
            commodities: 'Commodities',
        } satisfies Record<SnapshotKind, string>,
        statuses: {
            ok: 'OK',
            failed: 'Failed',
            rejected: 'Rejected',
        } satisfies Record<ScanStatus, string>,
        errorKinds: {
            source_unavailable: 'Source unreachable',
            source_status: 'Source answered with an error',
            source_decode: 'Source data unreadable',
            source_auth: 'Source rejected the credentials',
            storage: 'Storing the snapshot failed',
            no_snapshot: 'No stored snapshot to compare with',
            unknown: 'Unknown failure',
        } satisfies Record<ScanFailure, string>,
        statusHint: {
            ok: 'The snapshot was stored.',
            failed: 'The scan failed; the error says why.',
            rejected: 'The snapshot was far smaller than the previous one and was not stored.',
        } satisfies Record<ScanStatus, string>,
    },
}
