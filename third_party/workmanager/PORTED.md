# Code ported from workmanager

[fluttercommunity/flutter_workmanager](https://github.com/fluttercommunity/flutter_workmanager) is `MIT` (`LICENSE` here, shipped as
`LICENSE-WORKMANAGER`). One row per file that ports it (AGENTS.md porting rules 3, 4, 10). Pinned commit: `896c4c1`.

| Path | Commit | Parallax path | Kind | Dropped parts |
|---|---|---|---|---|
| `workmanager_apple/ios/workmanager_apple/Sources/workmanager_apple/BGContinuedProcessingTaskScheduler.swift` (`registerContinuedProcessingTask`, `scheduleContinuedProcessingTask`, `handleBGContinuedProcessingTask`) | `896c4c1` | `plugins/long-running-tasks/apple/LongRunning.swift` | port (Swift) | the Pigeon host API, stored input data, the operation queue, the debug hooks, macOS (it has no such task). Changed: the identifier is `<bundle id>.longrunning.<id>` under one wildcard; progress and the line under the title are the task's own |
