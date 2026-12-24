import Foundation
import SQLite3

/// What a column of a database can hold.
public enum SQLValue: Equatable, Sendable {
    case null
    case integer(Int64)
    case real(Double)
    case text(String)
    case blob(Data)
}

public struct SQLStatement: Equatable, Sendable, Decodable {
    public let sql: String
    /// The values for the `?` in the SQL.
    public let params: [SQLValue]
}

/// What a statement gave.
public struct SQLRows: Equatable, Sendable, Encodable {
    public var columns: [String] = []
    public var rows: [[SQLValue]] = []
    /// The number of rows that the statement inserted, updated or deleted.
    public var changed: Int64 = 0
}

/// The databases of the app, with the SQLite of the system. Use it only on one queue.
final class Databases: @unchecked Sendable {
    private let directory: URL
    private var open: [String: Connection] = [:]

    init(directory: URL) {
        self.directory = directory
    }

    /// Does the new migrations, and then all statements or none.
    func run(name: String, migrations: [String], statements: [SQLStatement]) -> EffectResult {
        do {
            let connection = try connection(name)
            try connection.migrate(migrations)
            return try .rows(
                connection.allOrNothing { try statements.map { try connection.run($0) } })
        } catch let error as SQLError {
            let reason: EffectResult.FailureReason = error.isConstraint ? .constraint : .io
            return .failed(reason: reason, message: error.message)
        } catch {
            return .failed(reason: .io, message: error.localizedDescription)
        }
    }

    private func connection(_ name: String) throws -> Connection {
        if let connection = open[name] { return connection }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        // Rust allows only characters that are fine for a file.
        let connection = try Connection(directory.appending(path: "\(name).sqlite").path)
        open[name] = connection
        return connection
    }
}

private struct SQLError: Error {
    let code: Int32
    let message: String

    // The other bits say which kind of rule it is.
    var isConstraint: Bool { code & 0xff == SQLITE_CONSTRAINT }
}

private final class Connection {
    private var database: OpaquePointer?
    /// The number of migrations that the file has, after ``migrate(_:)``.
    private var version: Int64?

    init(_ path: String) throws {
        let flags = SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_FULLMUTEX
        // Without `self`, whose `deinit` runs only after the end of `init`.
        do {
            try check(sqlite3_open_v2(path, &database, flags, nil))
            sqlite3_busy_timeout(database, 5_000)
            try run("PRAGMA journal_mode = WAL")
            // What is saved stays saved, even if the battery runs out.
            try run("PRAGMA synchronous = FULL")
            try run("PRAGMA foreign_keys = ON")
        } catch {
            sqlite3_close_v2(database)
            database = nil
            throw error
        }
    }

    deinit {
        sqlite3_close_v2(database)
    }

    func migrate(_ migrations: [String]) throws {
        if version == Int64(migrations.count) { return }
        guard case .integer(let done) = try run("PRAGMA user_version").rows.first?.first else {
            throw SQLError(code: SQLITE_ERROR, message: "the database has no version")
        }
        guard done <= migrations.count else {
            throw SQLError(
                code: SQLITE_ERROR, message: "a newer version of the app made the database")
        }
        if done < migrations.count {
            // So that a migration can replace a table that others refer to. This has no effect in
            // a transaction.
            try run("PRAGMA foreign_keys = OFF")
            defer { _ = try? run("PRAGMA foreign_keys = ON") }
            try allOrNothing {
                for sql in migrations[Int(done)...] { try run(sql) }
                guard try run("PRAGMA foreign_key_check").rows.isEmpty else {
                    throw SQLError(
                        code: SQLITE_CONSTRAINT,
                        message: "FOREIGN KEY constraint failed after the migrations")
                }
                try run("PRAGMA user_version = \(migrations.count)")
            }
        }
        version = Int64(migrations.count)
    }

    func allOrNothing<T>(_ work: () throws -> T) throws -> T {
        try run("BEGIN IMMEDIATE")
        do {
            let result = try work()
            try run("COMMIT")
            return result
        } catch {
            // SQLite has already done it after some errors.
            if sqlite3_get_autocommit(database) == 0 { try run("ROLLBACK") }
            throw error
        }
    }

    @discardableResult
    private func run(_ sql: String) throws -> SQLRows {
        try run(SQLStatement(sql: sql, params: []))
    }

    func run(_ statement: SQLStatement) throws -> SQLRows {
        let before = sqlite3_total_changes64(database)
        var prepared: OpaquePointer?
        try check(sqlite3_prepare_v2(database, statement.sql, -1, &prepared, nil))
        defer { sqlite3_finalize(prepared) }
        try bind(statement.params, to: prepared)

        var result = SQLRows()
        let columns = 0..<sqlite3_column_count(prepared)
        result.columns = columns.map { String(cString: sqlite3_column_name(prepared, $0)) }
        while true {
            let code = sqlite3_step(prepared)
            if code == SQLITE_DONE { break }
            if code != SQLITE_ROW { throw error(code) }
            try result.rows.append(columns.map { try value(prepared, $0) })
        }
        if sqlite3_total_changes64(database) > before {
            result.changed = sqlite3_changes64(database)
        }
        return result
    }

    private func bind(_ params: [SQLValue], to prepared: OpaquePointer?) throws {
        let expected = sqlite3_bind_parameter_count(prepared)
        guard params.count == expected else {
            throw SQLError(
                code: SQLITE_RANGE,
                message: "the SQL has \(expected) parameters, and got \(params.count) values")
        }
        // SQLite makes its own copy.
        let transient = unsafeBitCast(-1, to: sqlite3_destructor_type.self)
        for (index, value) in zip(Int32(1)..., params) {
            let code =
                switch value {
                case .null: sqlite3_bind_null(prepared, index)
                case .integer(let value): sqlite3_bind_int64(prepared, index, value)
                case .real(let value): sqlite3_bind_double(prepared, index, value)
                case .text(let value):
                    sqlite3_bind_text64(
                        prepared, index, value, UInt64(value.utf8.count), transient,
                        UInt8(SQLITE_UTF8))
                case .blob(let value) where value.isEmpty:
                    // An empty `Data` can have no address, and that would be a `NULL`.
                    sqlite3_bind_zeroblob(prepared, index, 0)
                case .blob(let value):
                    value.withUnsafeBytes {
                        sqlite3_bind_blob64(
                            prepared, index, $0.baseAddress, UInt64($0.count), transient)
                    }
                }
            try check(code)
        }
    }

    private func value(_ prepared: OpaquePointer?, _ column: Int32) throws -> SQLValue {
        switch sqlite3_column_type(prepared, column) {
        case SQLITE_INTEGER: return .integer(sqlite3_column_int64(prepared, column))
        case SQLITE_FLOAT:
            let value = sqlite3_column_double(prepared, column)
            // JSON has no such number.
            guard value.isFinite else {
                throw SQLError(code: SQLITE_ERROR, message: "a number is infinite")
            }
            return .real(value)
        case SQLITE_TEXT:
            guard let text = sqlite3_column_text(prepared, column) else { throw error(SQLITE_NOMEM) }
            let count = Int(sqlite3_column_bytes(prepared, column))
            return .text(String(decoding: UnsafeBufferPointer(start: text, count: count), as: UTF8.self))
        case SQLITE_BLOB:
            guard let bytes = sqlite3_column_blob(prepared, column) else { return .blob(Data()) }
            let count = Int(sqlite3_column_bytes(prepared, column))
            return .blob(Data(bytes: bytes, count: count))
        default: return .null
        }
    }

    private func check(_ code: Int32) throws {
        if code != SQLITE_OK { throw error(code) }
    }

    private func error(_ code: Int32) -> SQLError {
        SQLError(code: code, message: String(cString: sqlite3_errmsg(database)))
    }
}
