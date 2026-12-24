package com.everyrust.ui

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class DatabasesTest {
    @get:Rule val folder = TemporaryFolder()

    private val tables =
        listOf(
            "CREATE TABLE tea (id TEXT PRIMARY KEY, stock INTEGER CHECK (stock >= 0))",
            "CREATE TABLE bill (tea TEXT REFERENCES tea (id))",
        )

    private fun databases() = Databases(File(folder.root, "databases"))

    private fun Databases.run(
        vararg statements: Pair<String, List<SqlValue>>,
        migrations: List<String> = tables,
    ) = run(Effect.Database("shop", migrations, statements.map { SqlStatement(it.first, it.second) }))

    private fun rows(result: EffectResult) = (result as EffectResult.Rows).results

    private fun reason(result: EffectResult) = (result as EffectResult.Failed).reason

    private fun changed(count: Long) = SqlRows(emptyList(), emptyList(), count)

    @Test
    fun keepsEveryKindOfValue() {
        val values =
            listOf(
                SqlValue.Integer(Long.MIN_VALUE),
                SqlValue.Integer(Long.MAX_VALUE),
                SqlValue.Real(0.1),
                SqlValue.Real(5.0),
                SqlValue.Text("ཀ\u0000 'x' 🦀"),
                SqlValue.Text(""),
                SqlValue.Blob(byteArrayOf(0, -1)),
                SqlValue.Blob(byteArrayOf()),
                SqlValue.Null,
            )
        val columns = values.indices.map { "c$it" }
        val table = listOf("CREATE TABLE a (${columns.joinToString()})")
        val insert = "INSERT INTO a VALUES (${values.joinToString { "?" }})" to values
        assertEquals(
            listOf(changed(1), changed(1)),
            rows(databases().run(insert, insert, migrations = table)),
        )
        // As after a restart.
        assertEquals(
            listOf(SqlRows(columns, listOf(values, values), 0), changed(2)),
            rows(
                databases()
                    .run(
                        "SELECT * FROM a" to emptyList(),
                        "DELETE FROM a" to emptyList(),
                        migrations = table,
                    )
            ),
        )
    }

    @Test
    fun doesAllOrNothing() {
        val databases = databases()
        databases.run("INSERT INTO tea VALUES ('t', 1)" to emptyList())
        val sell =
            arrayOf(
                "INSERT INTO bill VALUES (?)" to listOf(SqlValue.Text("t")),
                "UPDATE tea SET stock = stock - 1" to emptyList(),
            )
        assertEquals(listOf(changed(1), changed(1)), rows(databases.run(*sell)))
        assertEquals(FailureReason.Constraint, reason(databases.run(*sell)))
        val count = "SELECT count(*) AS n FROM bill" to emptyList<SqlValue>()
        val one = listOf(SqlRows(listOf("n"), listOf(listOf(SqlValue.Integer(1))), 0))
        assertEquals(one, rows(databases.run(count)))
        val unknown = databases.run("INSERT INTO bill VALUES ('x')" to emptyList())
        assertEquals(FailureReason.Constraint, reason(unknown))
        // Mistakes in the SQL.
        val nothing = SqlValue.Null
        for (mistake in
            listOf(
                "SELEC 1" to emptyList(),
                "SELECT ?, ?" to listOf(nothing),
                "SELECT ?" to listOf(nothing, nothing),
                "SELECT 9e999" to emptyList(),
            )) assertEquals(FailureReason.Io, reason(databases.run(mistake)))
        assertEquals(one, rows(databases.run(count)))
    }

    @Test
    fun doesOnlyNewMigrations() {
        val first = databases()
        first.run(
            "INSERT INTO tea VALUES ('t', 1)" to emptyList(),
            "INSERT INTO bill VALUES ('t')" to emptyList(),
        )

        // It would leave a bill without its tea, so nothing changes.
        val broken = tables + listOf("CREATE TABLE x (y)", "DELETE FROM tea")
        assertEquals(FailureReason.Constraint, reason(first.run(migrations = broken)))

        val next =
            tables +
                listOf(
                    "CREATE TABLE new_tea (id TEXT PRIMARY KEY, name TEXT)",
                    "INSERT INTO new_tea SELECT id, 'old' FROM tea",
                    "DROP TABLE tea",
                    "ALTER TABLE new_tea RENAME TO tea",
                )
        val name = "SELECT name FROM tea JOIN bill ON tea = id" to emptyList<SqlValue>()
        val old = listOf(SqlRows(listOf("name"), listOf(listOf(SqlValue.Text("old"))), 0))
        // The first one is still open, as when only the code of the app is replaced.
        assertEquals(old, rows(first.run(name, migrations = next)))
        assertEquals(old, rows(databases().run(name, migrations = next)))
        // Foreign keys are on again.
        val bill = "INSERT INTO bill VALUES ('x')" to emptyList<SqlValue>()
        assertEquals(FailureReason.Constraint, reason(first.run(bill, migrations = next)))
        // An older version of the app.
        assertEquals(FailureReason.Io, reason(databases().run()))
    }

    @Test
    fun aFileThatIsNotADatabaseIsReported() {
        val file = File(folder.newFolder("databases"), "shop.sqlite")
        file.writeText("not a database ".repeat(100))
        assertEquals(FailureReason.Io, reason(databases().run()))
    }
}
