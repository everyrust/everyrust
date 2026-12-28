import BackgroundTasks
import EveryrustUI
import Foundation
import OSLog

/// The iOS part of the crate `everyrust_background`: `EveryrustApp(plugins: [BackgroundPlugin()])`.
///
/// iOS has to know what the app does in the background before it has launched, also when it
/// launches only for that, without a window. So make it in a property of your `App`, and give the
/// plugins to `EveryrustApp.prepare` in its `init`, so that it can start the Rust app:
///
/// ```swift
/// private let plugins: [any Plugin] = [BackgroundPlugin()]
///
/// init() { EveryrustApp.prepare(plugins: plugins) }
/// ```
///
/// The Rust app starts only when iOS gives the work time, or when the UI opens.
///
/// The work with the name `refresh` needs `$(PRODUCT_BUNDLE_IDENTIFIER).refresh` in
/// `BGTaskSchedulerPermittedIdentifiers` of the `Info.plist`.
public struct BackgroundPlugin: Plugin {
    public init() {
        Tasks.shared.prepare()
    }

    public func register(in registry: PluginRegistry) {
        registry.call("everyrust_background.schedule") { (task: ScheduleTask) in
            try Tasks.shared.schedule(task)
        }
        registry.call("everyrust_background.cancel") { (task: CancelTask) in
            Tasks.shared.cancel(task.name)
        }
        registry.call("everyrust_background.finish") { (task: FinishTask) in
            Tasks.shared.finish(task.name, success: task.success)
        }
        Tasks.shared.connect(registry)
    }
}

/// Each name is an identifier for `BGTaskScheduler` with this at the start.
private let prefix = (Bundle.main.bundleIdentifier ?? "") + "."

/// What iOS planned and runs, for all engines of the process.
@MainActor
private final class Tasks {
    static let shared = Tasks()

    private let log = Logger(subsystem: "everyrust", category: "background")
    private var isPrepared = false
    private weak var registry: PluginRegistry?
    /// Started by iOS before the Rust app was there. It gets them when it is connected.
    private var waiting: [String] = []
    private var running: [String: Running] = [:]

    private let permitted =
        Bundle.main.object(forInfoDictionaryKey: "BGTaskSchedulerPermittedIdentifiers")
        as? [String] ?? []

    /// iOS stops the app if this is later than its launch.
    func prepare() {
        guard !isPrepared else { return }
        isPrepared = true
        for identifier in permitted where identifier.hasPrefix(prefix) {
            let name = String(identifier.dropFirst(prefix.count))
            let isDone = BGTaskScheduler.shared.register(
                forTaskWithIdentifier: identifier, using: .main
            ) { @Sendable task in
                let task = Running(task: task)
                MainActor.assumeIsolated { Tasks.shared.start(name, task) }
            }
            if !isDone { log.error("iOS did not take the work \(identifier)") }
        }
    }

    func connect(_ registry: PluginRegistry) {
        self.registry = registry
        // The app is ready after this.
        Task {
            let started = waiting
            waiting = []
            for name in started { tell(name) }
        }
    }

    func schedule(_ task: ScheduleTask) throws {
        try submit(task)
        saved[task.name] = task.repeats ? task : nil
    }

    func cancel(_ name: String) {
        BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: prefix + name)
        saved[name] = nil
    }

    func finish(_ name: String, success: Bool) {
        waiting.removeAll { $0 == name }
        running.removeValue(forKey: name)?.task.setTaskCompleted(success: success)
    }

    private func start(_ name: String, _ task: Running) {
        // A request is for one run, so the next one is planned now.
        if let next = saved[name] {
            do { try submit(next) } catch { log.error("\(name) can't be planned again: \(error)") }
        }
        finish(name, success: false)
        running[name] = task
        let id = task.id
        // iOS calls it on another thread.
        task.task.expirationHandler = { @Sendable in
            Task { @MainActor in Tasks.shared.expire(name, id) }
        }
        if registry == nil {
            waiting.append(name)
            // Its plugins connect, and this one then tells it.
            if PluginRegistry.start() == nil {
                log.error("No app for \(name). Call EveryrustApp.prepare in the init of App")
            }
        } else {
            tell(name)
        }
    }

    private func tell(_ name: String) {
        guard let registry, registry.background(name) else {
            log.error("The app did not take the work \(name). Its export_app! needs a background")
            return finish(name, success: false)
        }
    }

    private func expire(_ name: String, _ id: ObjectIdentifier) {
        guard running[name]?.id == id else { return }
        if waiting.contains(name) {
            log.error("No app took the work \(name). Call EveryrustApp.prepare in the init of App")
        } else {
            log.warning("The time for the work \(name) is over")
            // So that the app stops. iOS wants the run to end now, so it does not wait for it.
            registry?.backgroundEnded(name)
        }
        finish(name, success: false)
    }

    private func submit(_ task: ScheduleTask) throws {
        let identifier = prefix + task.name
        guard permitted.contains(identifier) else {
            log.error("Add \(identifier) to BGTaskSchedulerPermittedIdentifiers in the Info.plist")
            throw PluginUnavailable()
        }
        let request: BGTaskRequest
        if task.charging {
            let processing = BGProcessingTaskRequest(identifier: identifier)
            processing.requiresExternalPower = true
            processing.requiresNetworkConnectivity = task.network
            request = processing
        } else {
            request = BGAppRefreshTaskRequest(identifier: identifier)
        }
        request.earliestBeginDate = Date(timeIntervalSinceNow: TimeInterval(task.seconds))
        do {
            try BGTaskScheduler.shared.submit(request)
        } catch let error as BGTaskScheduler.Error where error.code != .tooManyPendingTaskRequests {
            // The simulator, "Background App Refresh" turned off, or no "Background Modes".
            log.error("iOS can't plan \(identifier): \(error)")
            throw PluginUnavailable()
        }
    }

    /// The work that runs again, which iOS has to be asked for after each run.
    private var saved: [String: ScheduleTask] {
        get {
            let data = UserDefaults.standard.data(forKey: Self.key)
            let saved = data.flatMap {
                try? JSONDecoder().decode([String: ScheduleTask].self, from: $0)
            }
            return saved ?? [:]
        }
        set { UserDefaults.standard.set(try? JSONEncoder().encode(newValue), forKey: Self.key) }
    }

    private static let key = "everyrust.background"
}

/// iOS gives it to the main queue, and it can be completed from any thread.
private struct Running: @unchecked Sendable {
    let task: BGTask
    var id: ObjectIdentifier { ObjectIdentifier(task) }
}

// The same names as in Rust.

private struct ScheduleTask: Codable {
    let name: String
    let seconds: UInt64
    let repeats: Bool
    let network: Bool
    let charging: Bool
}

private struct CancelTask: Decodable {
    let name: String
}

private struct FinishTask: Decodable {
    let name: String
    let success: Bool
}
