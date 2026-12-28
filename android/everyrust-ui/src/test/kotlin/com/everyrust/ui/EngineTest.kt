package com.everyrust.ui

import java.io.File
import java.time.LocalDate
import java.time.LocalTime
import kotlin.system.measureTimeMillis
import kotlinx.serialization.json.JsonElement
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** Uses fixtures that the Rust tests in `everyrust_ui/tests/contract.rs` hold up to date. */
class EngineTest {
    private fun fixture(name: String) =
        File(System.getProperty("fixtures"), "$name.json").readText()

    private class Replies(vararg replies: String) : Transport {
        private val replies = ArrayDeque(replies.toList())

        override fun start() = replies.removeFirst().encodeToByteArray()

        override fun dispatch(event: ByteArray) = start()

        override fun resolve(response: ByteArray) = start()
    }

    private fun Engine(transport: Transport) =
        Engine(transport) { effect, _ -> error("unexpected $effect") }

    private fun UiNode.first(match: (Widget) -> Boolean): UiNode? =
        if (match(widget)) this else children.firstNotNullOfOrNull { it.first(match) }

    private val UiNode.texts: List<String>
        get() = (widget as? Widget.Text)?.let { listOf(it.value) } ?: children.flatMap { it.texts }

    private val Engine.list
        get() = root!!.first { it is Widget.List }!!

    @Test
    fun showsTheFirstScreen() {
        val engine = Engine(Replies(fixture("start")))
        assertNull(engine.failure)
        assertEquals(Widget.Tabs(0), engine.root!!.widget)
        assertEquals(listOf("a", "b", "c", "old"), engine.list.texts)
        assertEquals(
            Widget.TextField("Name", "Ünï \"quoted\"\n", multiline = true, FieldKind.Text, null, null),
            engine.root!!.first { it is Widget.TextField }!!.widget,
        )
    }

    @Test
    fun appliesEveryKindOfPatchAndKeepsNodes() {
        val engine = Engine(Replies(fixture("start"), fixture("change")))
        val list = engine.list
        val a = list.children[0]

        engine.send(engine.root!!, Action.Press)

        assertNull(engine.failure)
        assertEquals(listOf("b", "c", "a", "new"), list.texts)
        assertSame(a, list.children[2])
        assertNotNull(engine.root!!.first { it == Widget.Text("After", TextStyle.Title) })
    }

    @Test
    fun keepsTheThemeOfTheStart() {
        val engine = Engine(Replies(fixture("start"), fixture("change")))
        engine.send(engine.root!!, Action.Press)
        assertEquals(Corners.Square, engine.theme?.buttons)
        assertEquals(0x3A56C5, engine.theme?.accent?.fill)
        assertEquals(0xFFFFFF, engine.theme?.accent?.onFill)
    }

    @Test
    fun readsAndUpdatesTheLayout() {
        val engine = Engine(Replies(fixture("start"), fixture("change")))
        val price = engine.root!!.first { it == Widget.Row(Gap.Small, Align.End) }!!
        val form = engine.root!!.first { it == Widget.Column(Gap.None, Align.Center) }!!
        assertEquals(true, form.fill)
        assertEquals(false, price.fill)

        engine.send(engine.root!!, Action.Press)

        assertEquals(Widget.Column(Gap.Large, Align.Center), form.widget)
        assertEquals(true, price.fill)
        assertEquals(listOf(true, false), price.children.map { it.fill })
    }

    @Test
    fun readsImagesTogglesSheetsAndAlerts() {
        val engine = Engine(Replies(fixture("start"), fixture("change")))
        fun has(widget: Widget) = engine.root!!.first { it == widget } != null
        assertTrue(
            has(Widget.Image("https://example.com/a.png", "Apples", ImageSize.Wide(16, 9)))
        )
        assertTrue(has(Widget.Image("data:image/gif;base64,R0lG", "", ImageSize.Small)))
        assertTrue(has(Widget.Video("https://example.com/a.mp4", "How to brew", 16, 9)))
        assertTrue(has(Widget.Toggle("Gift", false)))
        assertTrue(has(Widget.Checkbox("Agree", false)))
        assertTrue(has(Widget.Select("Size", listOf("S", "L"), null, "Choose a size")))
        assertTrue(has(Widget.List(true, listOf(RowAction("Star", IconName.Star)))))
        val extras = listOf("Milk", "Sugar")
        assertTrue(has(Widget.MultiSelect("Extras", extras, listOf(), "Choose an extra")))
        fun town(suggestions: List<String>) =
            Widget.TextField("Town", "P", false, FieldKind.Text, null, suggestions)
        assertTrue(has(town(listOf())))
        assertTrue(has(Widget.Grid(2, Gap.Small)))
        assertTrue(has(Widget.Card(null)))
        assertTrue(has(Widget.Card("Open tea")))
        assertTrue(has(Widget.Cell(2)))
        assertTrue(has(Widget.Animated(Transition.Slide)))
        assertTrue(has(Widget.Tab("Icons", IconName.Settings, 0)))
        assertTrue(has(Widget.Icon(IconName.Cart, "Cart")))
        assertTrue(has(Widget.Icon(IconName.Filter, "Filter")))
        assertTrue(has(Widget.Stepper("Guests", 2, 1, 8, false)))
        assertTrue(has(Widget.Stepper("Packs", 1, 1, 9, true)))
        assertTrue(has(Widget.Section("Delivery", true)))
        assertTrue(has(Widget.Section("Returns", false)))
        assertTrue(has(Widget.Search("Find", "")))
        fun day(day: Int) = LocalDate.of(2026, 12, day)
        fun picker(value: LocalDate?, error: String?) =
            Widget.DatePicker("Day", value, day(2), day(30), error)
        assertTrue(has(picker(null, "Choose a day")))
        val names = listOf("Arrival", "Departure")
        fun stay(value: Days?, error: String?) =
            Widget.DateRangePicker("Stay", names, value, day(2), day(30), error)
        assertTrue(has(stay(null, "Choose your days")))
        assertTrue(has(Widget.DatePicker("Birthday", day(1), null, null, null)))
        assertTrue(has(Widget.TimePicker("Time", null, "Choose a time")))
        assertTrue(has(Widget.DateText(day(1), TextStyle.Caption)))
        assertTrue(has(Widget.TimeText(LocalTime.of(14, 30), TextStyle.Body)))
        assertFalse(has(Widget.Sheet))

        engine.send(engine.root!!, Action.Press)

        assertTrue(has(Widget.Tab("Icons", IconName.Settings, 3)))
        assertTrue(has(Widget.Search("Find", "b")))
        assertTrue(has(picker(day(24), null)))
        assertTrue(has(stay(Days(day(24), day(26)), null)))
        assertTrue(has(Widget.TimePicker("Time", LocalTime.of(9, 5), null)))
        assertTrue(has(Widget.DateText(day(24), TextStyle.Caption)))
        assertTrue(has(Widget.Toggle("Gift", true)))
        assertTrue(has(Widget.Checkbox("Agree", true)))
        assertTrue(has(Widget.Select("Size", listOf("S", "L"), 1, null)))
        assertTrue(has(Widget.MultiSelect("Extras", extras, listOf(0, 1), null)))
        assertTrue(has(town(listOf("Paro", "Punakha"))))
        assertTrue(has(Widget.Grid(3, Gap.Small)))
        assertTrue(has(Widget.Sheet))
        assertTrue(has(Widget.Alert("Delete it?", "For ever.", "Keep")))
    }

    @Test
    fun aRejectedEventIsNotAFailure() {
        val reply = """{"patches":[],"effects":[],"error":"node 7 is not in the UI tree"}"""
        val engine = Engine(Replies(fixture("start"), reply))
        engine.send(engine.root!!, Action.Press)
        assertNull(engine.failure)
    }

    @Test
    fun aPatchForAnUnknownNodeIsAFailure() {
        val reply = """{"patches":[{"op":"remove","parent":999,"id":1}],"effects":[],"error":null}"""
        val engine = Engine(Replies(fixture("start"), reply))
        engine.send(engine.root!!, Action.Press)
        assertNotNull(engine.failure)
    }

    @Test
    fun eventsMatchTheFixtureThatRustReads() {
        val actions =
            listOf(
                Action.Press,
                Action.Change("ü"),
                Action.Select(2),
                Action.Back(1),
                Action.Delete(9),
                Action.RowAction(9, 1),
                Action.Resize(834),
                Action.Toggle(true),
                Action.Step(3),
                Action.PickDate(LocalDate.of(2026, 12, 24)),
                Action.PickTime(LocalTime.of(9, 5)),
                Action.PickDates(LocalDate.of(2026, 12, 24), LocalDate.of(2026, 12, 26)),
                Action.Close,
                Action.Phase(false),
                Action.Online(false),
                Action.Link("https://example.com/a?b=c"),
                Action.Background("refresh"),
                Action.BackgroundEnded("refresh"),
            )
        val actual = json.encodeToString(actions.map { UiEvent(7, it) })
        assertEquals(
            json.decodeFromString<JsonElement>(fixture("events")),
            json.decodeFromString<JsonElement>(actual),
        )
    }

    @Test
    fun filtersALongList() {
        fun row(id: Long) =
            """{"id":$id,"widget":{"type":"text","value":"$id","style":"body"},"fill":false,"children":[]}"""
        fun reply(patches: List<String>) =
            """{"patches":[${patches.joinToString(",")}],"effects":[],"error":null}"""
        val ids = (2L..10_001L).toList()
        val hidden = ids.filter { '1' !in it.toString() }
        val rows = ids.joinToString(",") { row(it) }
        val root = """{"id":1,"widget":{"type":"list","deletable":false,"actions":[]},"fill":false,"children":[$rows]}"""
        val engine =
            Engine(
                Replies(
                    reply(listOf("""{"op":"root","node":$root}""")),
                    reply(hidden.map { """{"op":"remove","parent":1,"id":$it}""" }),
                    // From last to first, as Rust sends them.
                    reply(
                        hidden.reversed().map {
                            val before = if (it == 10_001L) null else it + 1
                            """{"op":"insert","parent":1,"before":$before,"node":${row(it)}}"""
                        }
                    ),
                )
            )
        val list = engine.root!!

        val filter = measureTimeMillis { engine.send(list, Action.Press) }
        assertEquals(ids - hidden.toSet(), list.children.map { it.id })
        val clear = measureTimeMillis { engine.send(list, Action.Press) }
        assertEquals(ids, list.children.map { it.id })
        println("TIMING filter $filter ms, clear $clear ms")
    }
}
