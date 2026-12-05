# Changelog

## [0.1.11](https://github.com/BentBr/RAuction/compare/rauction-v0.1.10...rauction-v0.1.11) (2026-12-05)


### Bug Fixes

* **config:** keep ended listings for 3 days instead of 30 ([#39](https://github.com/BentBr/RAuction/issues/39)) ([3f18ccc](https://github.com/BentBr/RAuction/commit/3f18cccd50fd4eac4b92f96fc38f23c3b21c6c437768b222552331f9267a36b1))

## [0.1.10](https://github.com/BentBr/RAuction/compare/rauction-v0.1.9...rauction-v0.1.10) (2026-12-03)


### Features

* **fees:** respect the auction house cut and deposit in deals and on the item page ([#37](https://github.com/BentBr/RAuction/issues/37)) ([092c0f9](https://github.com/BentBr/RAuction/commit/092c0f9e0312eb6a08b5555e59df966987b6d714be63d179c8fa6537f76c1917))

## [0.1.9](https://github.com/BentBr/RAuction/compare/rauction-v0.1.8...rauction-v0.1.9) (2026-12-03)


### Features

* **persistence:** weight the day's median sold price by units ([#36](https://github.com/BentBr/RAuction/issues/36)) ([74f56d3](https://github.com/BentBr/RAuction/commit/74f56d349a010afadbc999c6614621f26bb60eb1c93ae372031d37f0f8b4f409))


### Bug Fixes

* **deps:** replace the yanked pin-project-lite 0.2.18 with 0.2.19 ([#34](https://github.com/BentBr/RAuction/issues/34)) ([ffe320e](https://github.com/BentBr/RAuction/commit/ffe320edf5bdefc1d657e1c8d59bb52a7d26f19e15496183fad79f22efd8f7af))

## [0.1.8](https://github.com/BentBr/RAuction/compare/rauction-v0.1.7...rauction-v0.1.8) (2026-12-03)


### Features

* **deals:** usual price from estimated sales, suggested price, deal on the item page ([#33](https://github.com/BentBr/RAuction/issues/33)) ([225d6b3](https://github.com/BentBr/RAuction/commit/225d6b38278034b571ce3deb01bf2475e6688dd94905a06107bc541a618f9e4e))
* **fe:** remember the search of the deals and the item list ([#32](https://github.com/BentBr/RAuction/issues/32)) ([58a9535](https://github.com/BentBr/RAuction/commit/58a95352ed977c4c1572d39ba4ff2aeac6606a51974eae68376fee5330fd73f4))


### Bug Fixes

* **fe:** learn about new scans on an open page ([#30](https://github.com/BentBr/RAuction/issues/30)) ([0829565](https://github.com/BentBr/RAuction/commit/08295659b64daf14fffa6c6ac0850659062cd40f1647d49ed20e86d47a6b86f1))

## [0.1.7](https://github.com/BentBr/RAuction/compare/rauction-v0.1.6...rauction-v0.1.7) (2026-12-02)


### Features

* sold chart like the price chart, ranges day, week and all ([#29](https://github.com/BentBr/RAuction/issues/29)) ([462ae0d](https://github.com/BentBr/RAuction/commit/462ae0d004c9ee7e2f29aed7d51301f1d001903a804028fc17ed6f485694e80f))


### Performance Improvements

* **persistence:** read the newest statistics through the primary key, no JIT ([#27](https://github.com/BentBr/RAuction/issues/27)) ([8686e5b](https://github.com/BentBr/RAuction/commit/8686e5bfc07e37c03e765b3f72c6486ee6385808e61b51509cb02ac5dd601708))

## [0.1.6](https://github.com/BentBr/RAuction/compare/rauction-v0.1.5...rauction-v0.1.6) (2026-12-02)


### Features

* **fe:** link the source code in the footer ([#17](https://github.com/BentBr/RAuction/issues/17)) ([e64d58a](https://github.com/BentBr/RAuction/commit/e64d58a80fef2afda522b51546a7430a5f12cb0acec54e2a131f1f315449f3a2))
* **fe:** show the sold-per-day history in every range ([#22](https://github.com/BentBr/RAuction/issues/22)) ([96b3433](https://github.com/BentBr/RAuction/commit/96b3433a89bab9216269154533bf5f7af45ca660f55a2c7065deb21152004707))
* more filters on the suggested buys ([#20](https://github.com/BentBr/RAuction/issues/20)) ([f2487a2](https://github.com/BentBr/RAuction/commit/f2487a24e93978fd4152fa9a83cd530abe8d7ab6a442563ba045a4d7f4438233))
* one variant per random suffix, like the game ([#21](https://github.com/BentBr/RAuction/issues/21)) ([6e8467c](https://github.com/BentBr/RAuction/commit/6e8467cb04323a746b7a7809f38b3ba8128d42671f4a5586a236d2bc8358eb8f))
* scan the Hardcore houses by default ([#18](https://github.com/BentBr/RAuction/issues/18)) ([c613521](https://github.com/BentBr/RAuction/commit/c613521c335164585cf5d0ca32bd076dbf50831824e47df0ba28a1112169f047))


### Bug Fixes

* **fe:** align the deal settings fields ([#25](https://github.com/BentBr/RAuction/issues/25)) ([83e1835](https://github.com/BentBr/RAuction/commit/83e183574b3966162fe5703567b79a15904b7a540a537241bf66e9a239261115))


### Performance Improvements

* **api:** compress responses with zstd or gzip ([#26](https://github.com/BentBr/RAuction/issues/26)) ([ec70b8e](https://github.com/BentBr/RAuction/commit/ec70b8e3cf64251dc0a748d7674b97d089143e5b0410a836fb35d8af6175fa9e))
* **fe:** compress every text response and ship precompressed assets ([#16](https://github.com/BentBr/RAuction/issues/16)) ([daaa220](https://github.com/BentBr/RAuction/commit/daaa2205e8c4fbc05b4f7881df5a25651f2cd0189cdf6a8e12e2027a94faacd8))

## [0.1.5](https://github.com/BentBr/RAuction/compare/rauction-v0.1.4...rauction-v0.1.5) (2026-12-01)


### Performance Improvements

* store snapshots in seconds on a small server ([891e4a8](https://github.com/BentBr/RAuction/commit/891e4a889ce40b46704f0f49be5383ed91944b89cc8a99b2583418bf1aa3e69d))

## [0.1.4](https://github.com/BentBr/RAuction/compare/rauction-v0.1.3...rauction-v0.1.4) (2026-12-01)


### Features

* item tooltips, new header and footer, lookups after the first scan ([84b4914](https://github.com/BentBr/RAuction/commit/84b491457e93a61812a563755b91c128f631a05756c309a36f4875fcc0b7e15a))


### Bug Fixes

* **ci:** cache the pinned tools with their install records, accept release-please branches ([998f5d1](https://github.com/BentBr/RAuction/commit/998f5d1c0294de13e84d17ad34b791fc284f4962db5b79fc1d2feff5d98f43f8))

## [0.1.3](https://github.com/BentBr/RAuction/compare/rauction-v0.1.2...rauction-v0.1.3) (2026-12-01)


### Features

* readable names for item variants ([d64caf8](https://github.com/BentBr/RAuction/commit/d64caf8f00a4c8702501742d90d92429ba2fd30befc1a3a26a1c93e138cd3a0e))

## [0.1.2](https://github.com/BentBr/RAuction/compare/rauction-v0.1.1...rauction-v0.1.2) (2026-12-01)


### Features

* **api:** faction selection for the item list, deal settings in the response, and hardening ([#6](https://github.com/BentBr/RAuction/issues/6)) ([f580b5e](https://github.com/BentBr/RAuction/commit/f580b5e60ee4f16b63cf4c9869c182c58785449ae5bb925d10fafcf2ede6590a))
* **fe:** ruleset in the address, faction selection, visible deal defaults and clearer item filters ([a168788](https://github.com/BentBr/RAuction/commit/a16878899bb78a4950b54d87f4e31e6231625357e89e830ea8f3c763c4149b0f))

## [0.1.1](https://github.com/BentBr/RAuction/compare/rauction-v0.1.0...rauction-v0.1.1) (2026-12-01)


### Features

* auction house scanner, api and frontend ([8537237](https://github.com/BentBr/RAuction/commit/853723766e8b4d6b04cddd8fa909f6ad4f215a0bd19504ce3bf81181b77cd3c7))


### Bug Fixes

* **ci:** create the badge branch in the object format of the repository ([#2](https://github.com/BentBr/RAuction/issues/2)) ([f713f3d](https://github.com/BentBr/RAuction/commit/f713f3d18ca4ac4a0bf79f549c1099d266c2422ac79d8d08199666bc75d5fb72))
* **config:** redact database url in debug output and run cargo through compose ([2d434de](https://github.com/BentBr/RAuction/commit/2d434de4789ec7d69beb76f622e1e7d589b40335e8737d7c58273da111c4b761))
* **hooks:** remove bypass switches ([6d47c19](https://github.com/BentBr/RAuction/commit/6d47c19a404a6ae0bff1c9002a85e0178d6f880cae4235919b501f0cb17d31f2))
* **release:** reach the lockfile package names through their tagged value ([#4](https://github.com/BentBr/RAuction/issues/4)) ([90cab45](https://github.com/BentBr/RAuction/commit/90cab45a3a355034e11e43325eb8a0672ad7f782fec49d5add0f335a9c125467))
