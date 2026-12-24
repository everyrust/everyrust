package com.everyrust.ui

import android.content.ContextWrapper
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PluginTest {
    @Serializable private class Double(val number: Int)

    private object TestPlugin : Plugin {
        override fun register(registry: PluginRegistry) {
            registry.call("test.double") { _, input: Double ->
                when (input.number) {
                    1 -> throw PluginUnavailable()
                    2 -> error("too small")
                    3 -> throw PluginDenied()
                    else -> input.number * 2
                }
            }
            registry.call("test.nothing") { _, _: Double -> }
        }
    }

    private fun fixture(name: String) =
        File(System.getProperty("fixtures"), "$name.json").readText()

    private fun registry() =
        PluginRegistry(listOf(TestPlugin), ContextWrapper(null), Dispatchers.Unconfined)

    @Test
    fun callsAndEventsMatchTheFixtures() {
        val events = mutableListOf<JsonElement>()
        val responses = mutableListOf<JsonElement>()
        val nothing = """{"patches":[],"effects":[],"error":null}""".encodeToByteArray()
        val transport =
            object : Transport {
                override fun start() = fixture("plugin").encodeToByteArray()

                override fun dispatch(event: ByteArray): ByteArray {
                    events += json.parseToJsonElement(event.decodeToString())
                    return nothing
                }

                override fun resolve(response: ByteArray): ByteArray {
                    responses += json.parseToJsonElement(response.decodeToString())
                    return nothing
                }
            }
        val engine = Engine(transport, registry()) { effect, _ -> error("unexpected $effect") }
        assertNull(engine.failure)

        val dial = engine.root!!.children[0]
        assertEquals(Widget.Plugin("test.dial", """{"label":"Volume"}"""), dial.widget)
        engine.send(dial, Action.Plugin("7"))

        val expected = json.parseToJsonElement(fixture("pluginReplies")).jsonObject
        assertEquals(expected["results"], JsonArray(responses.take(4)))
        assertEquals(expected["event"], events.single())
    }

    @Test
    fun nothingIsNullAndAMissingPluginIsUnavailable() {
        val results = mutableListOf<EffectResult>()
        registry().run("test.nothing", """{"number":1}""", results::add)
        registry().run("test.other", "{}", results::add)
        assertEquals("null", (results[0] as EffectResult.Plugin).output)
        assertEquals(FailureReason.Unavailable, (results[1] as EffectResult.Failed).reason)
    }
}
