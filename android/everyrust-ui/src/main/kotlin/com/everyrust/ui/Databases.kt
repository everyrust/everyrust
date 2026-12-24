package com.everyrust.ui

import android.database.SQLException
import androidx.sqlite.SQLITE_DATA_BLOB
import androidx.sqlite.SQLITE_DATA_FLOAT
import androidx.sqlite.SQLITE_DATA_INTEGER
import androidx.sqlite.SQLITE_DATA_TEXT
import androidx.sqlite.SQLiteConnection
import androidx.sqlite.SQLiteStatement
import androidx.sqlite.driver.bundled.BundledSQLiteDriver
import java.io.File
import java.io.IOException
import java.nio.file.Files

/**
 * The databases of the app. They use the SQLite that is a part of the app, because the one of an
 * older Android doesn't know all SQL. Use this only on one thread.
 */
internal class Databases(private val directory: File) {
    private val open = mutableMapOf<String, Database>()

    /** Does the new migrations, and then all statements or none. */
    fun run(effect: Effect.Database): EffectResult =
        try {
            val database = open.getOrPut(effect.name) { Database(file(effect.name)) }
            database.migrate(effect.migrations)
            EffectResult.Rows(
                database.allOrNothing { effect.statements.map { database.run(it.sql, it.params) } }
            )
        } catch (e: SQLException) {
            EffectResult.Failed(
                if (e.isConstraint()) FailureReason.Constraint else FailureReason.Io,
                e.message ?: e.toString(),
            )
        } catch (e: IOException) {
            EffectResult.Failed(FailureReason.Io, e.message ?: e.toString())
        }

    private fun file(name: String): String {
        Files.createDirectories(directory.toPath())
        // Rust allows only characters that are fine for a file.
        return File(directory, "$name.sqlite").path
    }
}

/** The library has the code of SQLite only in the text. */
private fun SQLException.isConstraint(): Boolean {
    val code = Regex("""Error code: (\d+)""").find(message.orEmpty())?.groupValues?.get(1)
    // The other bits say which kind of rule it is.
    return code != null && code.toInt() and 0xff == SQLITE_CONSTRAINT
}

private const val SQLITE_CONSTRAINT = 19

private class Database(path: String) {
    private val connection: SQLiteConnection = BundledSQLiteDriver().open(path)

    /** The number of migrations that the file has, after [migrate]. */
    private var version: Long? = null

    init {
        try {
            run("PRAGMA busy_timeout = 5000")
            run("PRAGMA journal_mode = WAL")
            // What is saved stays saved, even if the battery runs out.
            run("PRAGMA synchronous = FULL")
            run("PRAGMA foreign_keys = ON")
        } catch (e: SQLException) {
            connection.close()
            throw e
        }
    }

    fun migrate(migrations: List<String>) {
        if (version == migrations.size.toLong()) return
        val done = number("PRAGMA user_version")
        if (done > migrations.size) {
            throw SQLException("a newer version of the app made the database")
        }
        if (done < migrations.size) {
            // So that a migration can replace a table that others refer to. This has no effect in
            // a transaction.
            run("PRAGMA foreign_keys = OFF")
            try {
                allOrNothing {
                    migrations.drop(done.toInt()).forEach { run(it) }
                    if (run("PRAGMA foreign_key_check").rows.isNotEmpty()) {
                        throw SQLException(
                            "Error code: $SQLITE_CONSTRAINT, " +
                                "message: FOREIGN KEY constraint failed after the migrations"
                        )
                    }
                    run("PRAGMA user_version = ${migrations.size}")
                }
            } finally {
                run("PRAGMA foreign_keys = ON")
            }
        }
        version = migrations.size.toLong()
    }

    fun <T> allOrNothing(work: () -> T): T {
        run("BEGIN IMMEDIATE")
        try {
            return work().also { run("COMMIT") }
        } catch (e: SQLException) {
            // SQLite has already done it after some errors.
            if (connection.inTransaction()) run("ROLLBACK")
            throw e
        }
    }

    fun run(sql: String, params: List<SqlValue> = emptyList()): SqlRows {
        val before = number("SELECT total_changes()")
        val (columns, rows) =
            connection.prepare(sql).use { statement ->
                statement.bind(params)
                val columns = List(statement.getColumnCount(), statement::getColumnName)
                columns to
                    buildList { while (statement.step()) add(columns.indices.map(statement::value)) }
            }
        val isChange = number("SELECT total_changes()") > before
        return SqlRows(columns, rows, if (isChange) number("SELECT changes()") else 0)
    }

    private fun number(sql: String): Long =
        connection.prepare(sql).use {
            it.step()
            it.getLong(0)
        }
}

private fun SQLiteStatement.bind(params: List<SqlValue>) {
    // SQLite takes a missing value for NULL. It has a place for one more only if one is missing.
    val isMissing =
        try {
            bindNull(params.size + 1)
            true
        } catch (_: SQLException) {
            false
        }
    if (isMissing) throw SQLException("the SQL has more parameters than the ${params.size} values")
    params.forEachIndexed { index, value ->
        when (value) {
            SqlValue.Null -> bindNull(index + 1)
            is SqlValue.Integer -> bindLong(index + 1, value.value)
            is SqlValue.Real -> bindDouble(index + 1, value.value)
            is SqlValue.Text -> bindText(index + 1, value.value)
            is SqlValue.Blob -> bindBlob(index + 1, value.value)
        }
    }
}

private fun SQLiteStatement.value(column: Int): SqlValue =
    when (getColumnType(column)) {
        SQLITE_DATA_INTEGER -> SqlValue.Integer(getLong(column))
        SQLITE_DATA_FLOAT -> {
            val value = getDouble(column)
            // JSON has no such number.
            if (value.isInfinite()) throw SQLException("a number is infinite")
            SqlValue.Real(value)
        }
        SQLITE_DATA_TEXT -> SqlValue.Text(getText(column))
        SQLITE_DATA_BLOB -> SqlValue.Blob(getBlob(column))
        else -> SqlValue.Null
    }
