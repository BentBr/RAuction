export default {
    scans: {
        title: 'Scans',
        subtitle: 'Every stored scan of the market, newest first.',
        started: 'Started',
        kind: 'Kind',
        status: 'Status',
        listings: 'Listings',
        skipped: 'Skipped',
        published: 'Published by source',
        error: 'Error',
        empty: 'No scans stored for this market yet.',
        kinds: {
            items: 'Items',
            commodities: 'Commodities',
        },
        statuses: {
            ok: 'OK',
            failed: 'Failed',
            rejected: 'Rejected',
        },
        errorKinds: {
            source_unavailable: 'Source unreachable',
            source_status: 'Source answered with an error',
            source_decode: 'Source data unreadable',
            source_auth: 'Source rejected the credentials',
            storage: 'Storing the snapshot failed',
            unknown: 'Unknown failure',
        },
        statusHint: {
            ok: 'The snapshot was stored.',
            failed: 'The scan failed; the error says why.',
            rejected: 'The snapshot was far smaller than the previous one and was not stored.',
        },
    },
}
