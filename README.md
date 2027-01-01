<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="next/brand/utm-on-dark.svg">
    <img src="next/brand/utm-on-light.svg" width="178" alt="UTM">
  </picture>
  <h1>UEFN Transaction Manager</h1>
  <p>Design what players can buy on your island, decide what they receive and generate the Verse that connects it all.</p>
  <p>
    <a href="https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v5.0.0"><img alt="UTM 5.0.0 manual downloads" src="https://img.shields.io/badge/UTM-5.0.0-24c7dd?style=flat-square"></a>
    <a href="https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.7.0"><img alt="4.x updater · Version 4.7.0" src="https://img.shields.io/badge/4.x%20updater%20version-4.7.0-405770?style=flat-square"></a>
    <a href="https://discord.gg/playadept"><img alt="ADEPT Discord" src="https://img.shields.io/discord/790712680482603038?label=Discord&logo=discord&logoColor=white&color=5865F2&style=flat-square"></a>
  </p>
  <p>
    <a href="https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v5.0.0"><strong>Get UTM 5 for Windows or Linux</strong></a>
    &nbsp; · &nbsp;
    <a href="docs/UTM5-PREVIEW.md">Setup and checksums</a>
  </p>
  <p>
    <a href="https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/download/v4.7.0/UEFN-Transaction-Manager-Installer.exe">4.7.0 Windows installer</a>
    &nbsp; · &nbsp;
    <a href="https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/download/v4.7.0/UEFN-Transaction-Manager-Portable.zip">4.7.0 portable ZIP</a>
    &nbsp; · &nbsp;
    <a href="https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.7.0">4.7.0 release notes</a>
  </p>
</div>

**Start with UTM 5.** Extract the download into a new folder and open **Explore Summit Isles**. Try selling the same pass to a new player and a returning owner, then compare a price change without touching your island.

**Using 4.x?** The [4.7.0 compatibility update](#start-with-470) keeps your existing Windows updater and lets you review a project in UTM 5 before switching. You can stay in 4.x or return using the retained host. Both existing Windows update channels now offer 4.7.0. [4.6.1 remains available as a fallback](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.6.1). [Back up your island before switching](docs/UPGRADING-UTM.md).

[![Store preview in UTM 5. The example player owns zero of one Expedition Pass. The 750 V-Buck listing is selected in Summit Isles.](docs/assets/utm5/storefront.png)](docs/assets/utm5/storefront.png)

[Explore UTM 5](#explore-utm-5) · [Connect an agent](#connect-an-agent) · [Protect an existing island](#protect-an-existing-island) · [Start with 4.7.0](#start-with-470) · [Documentation](#documentation)

## Explore UTM 5

UTM 5 brings catalog editing, storefront previews, transaction tests and generated Verse into a local workspace. The desktop and command line use the same Rust catalog engine. You can try the example without opening UEFN, signing in or making a purchase.

### See what a returning player can buy

Open **Explore Summit Isles** and select the **Expedition Pass** in **Store preview**. The pass can be held once. Give the sample player one pass, then open Mountain Lodge. The **Weekend Pass** is a different listing for the same item. Owning one blocks both offers.

In **Test bench → Matrix**, compare the starting inventory and replay each result. A successful guard check can mean UTM correctly blocked an attempt. Check the event trace to see whether a purchase prompt appeared.

| Starting inventory | Simulated result | New units | Simulated spend |
| --- | --- | ---: | ---: |
| No pass | First purchase succeeds | 1 | 750 V-Bucks |
| No pass | Player cancels the prompt | 0 | 0 |
| One Expedition Pass | Already owned, no prompt | 0 | 0 |

### Review a price change before saving

Save a first purchase, a cancellation and a concurrent Prism Shards request as checks. Change the Expedition Pass from **750 to 700** in the draft and replay them. The first purchase now costs 50 less. The canceled prompt shows a new listing price and still spends zero. The unrelated Prism Shards check stays green.

[![Saved checks compare a 750 V-Buck baseline with a 700 V-Buck draft. Two results changed and one still matches.](docs/assets/utm5/saved-checks.png)](docs/assets/utm5/saved-checks.png)

Choose **Undo change** and rerun the checks to confirm the original results. For a larger edit, preview an imported proposal or a batch price change in **Changes**. Compare the affected fields, storefronts and Verse before saving. Use **Economy audit** to trace shared items and compare a bundle with its individual prices.

[Run the local exercise](next/QA.md) · [Compare two price proposals with an agent](next/launch/pass-review/workflow/README.md) · [Desktop setup](docs/UTM5-PREVIEW.md)

### Platform support

The Windows x64 desktop uses the system WebView2 runtime. The native Linux x86-64 desktop uses GTK 3 and WebKitGTK 4.1. Use Linux for local catalog work, simulation and agent workflows. The Linux checks use virtual X11 and Wayland displays. Physical CachyOS/KDE sessions and UEFN through Wine remain unverified.

The example simulates player state and transaction outcomes locally. Real eligibility, fulfillment, gameplay and policy compliance need their own checks.

## Connect an agent

Use **UTM MCP** for the catalog and **Unreal MCP** for supported editor operations. Keep both pointed at the same project.

- In **4.7.0**, open **Agent Integration** and follow the [client setup guide](docs/AGENT_INTEGRATION.md).
- In **UTM 5**, enable the local project endpoint in **Agent access**. Copy the scoped configuration. Ask the client to call `describe_operation_contract` and `get_project_context` before proposing changes. A shared draft edit needs an active operation, a current revision and a matching preflight. Saving requires separate approval.

Try a read-only request first.

> Find every listing that grants this pass. Compare a new player with someone who already owns it. Preview a price of 700, show which saved checks would change and leave my draft untouched.

After you authorize an edit, open **Changes → Activity** to see what the agent changed. Check **Fields** and **Verse diff** before syncing.

[![The Changes activity log shows an MCP agent adding Cloudline Station to a disposable project draft.](docs/assets/utm5/agent-edit.png)](docs/assets/utm5/agent-edit.png)

[Project-scoped MCP](next/AGENTS-HTTP.md) · [CLI and stdio](next/CONTRACT.md) · [Unreal MCP documentation](https://dev.epicgames.com/documentation/fortnite/uefn-mcp)

## Protect an existing island

Back up the project and choose **Tools → Export JSON preset** in 4.7.0 before changing an established catalog. Preserve published `verseKey` values, module names, retired keys and entitlement identities. For hand-written Marketplace code, follow the [adoption guide](docs/AGENT_INTEGRATION.md#existing-project-migration).

Keep the full portable folder when you update. Never extract UTM 5 over an installed or portable 4.x client. Check the selected managed Verse filename each time you switch versions. Restoring an app cannot undo a project write.

[Update and recovery guide](docs/UPGRADING-UTM.md) · [Review a copy](docs/UTM5-PREVIEW.md#keep-a-way-back) · [Stable generated identifiers](docs/STABLE_GENERATED_IDENTIFIERS.md)

## Start with 4.7.0

1. **Choose the island.** Install UTM for your Windows user or extract the entire portable ZIP into its own folder. Open the island in UEFN and select the same `.uefnproject` in UTM. Enable **Project → Project Settings → Beta Access → Python Editor Scripting** for editor operations.
2. **Define what the player receives.** Use a durable entitlement for an access pass or a consumable for a supply crate. Set the description, price, icon, ownership limit and availability. An alternate offer can sell the same entitlement under different conditions.
3. **Arrange your store.** Add listings to All Offers or a focused storefront. Combine items into bundles and choose fixed, fill-to-max or runtime quantities where supported.
4. **Connect your gameplay.** Resolve validation issues, generate and compile `managed_transactions.verse`, then place and wire the generated device. Keep rewards, progression and eligibility in your own Verse. Test the island before publishing.

[Illustrated 4.x guide](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/blob/v4.6.1/README.md#quick-start) · [Generated Verse API](docs/GENERATED_VERSE_REFERENCE.md) · [Troubleshooting](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/blob/v4.6.1/README.md#troubleshooting-and-limits)

**Paid random items.** Transaction Manager's odds field is optional. For a paid random item, show players the accurate numerical odds of every possible outcome before purchase. If you leave the field blank, provide that disclosure elsewhere in the island and clearly direct players to it. See [Epic’s in-island monetization guidelines](https://dev.epicgames.com/documentation/en-us/fortnite/guidelines-for-in-island-monetization-in-fortnite).

## Documentation

- [Product page](https://adeptinteractive.net/tools/uefn-transaction-manager) · [4.7.0 release](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/tag/v4.7.0) · [Community](https://discord.gg/playadept)
- [Build from source](next/README.md) · [Windows checks](next/WINDOWS-BUILD.md) · [Linux requirements](next/LINUX-RUN.md)
- [Report a bug](https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/issues) · [Report a security issue](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [Contributor agreement](CLA-ACCEPTANCE.md)

## License

Copyright © 2026 AD3PT Interactive Inc., operating as ADEPT Interactive and ADEPT. See the [ADEPT Source-Available License](LICENSE) for evaluation, contribution, redistribution, commercial use and brand terms.

UEFN Transaction Manager is an independent community tool. UEFN and Fortnite are products of Epic Games. Epic Games does not endorse or sponsor UTM.
