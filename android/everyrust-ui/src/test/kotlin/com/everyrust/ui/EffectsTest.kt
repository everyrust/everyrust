package com.everyrust.ui

import java.io.File
import java.time.LocalDate
import java.time.LocalTime
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import kotlinx.serialization.json.JsonElement
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.SocketPolicy
import okio.Buffer
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class EffectsTest {
    @get:Rule val folder = TemporaryFolder()

    private fun fixture(name: String) =
        File(System.getProperty("fixtures"), "$name.json").readText()

    private fun effects() = NativeEffects(File(folder.root, "storage")) { it.run() }

    private fun NativeEffects.result(effect: Effect): EffectResult =
        CompletableFuture<EffectResult>()
            .also { run(effect, it::complete) }
            .get(20, TimeUnit.SECONDS)

    private fun NativeEffects.value(effect: Effect) =
        (result(effect) as EffectResult.Value).value?.decodeToString()

    private val bytes = byteArrayOf(0, -1)

    @Test
    fun effectsAndResultsMatchTheFixtures() {
        val results =
            listOf(
                EffectResult.Response(200, listOf(HttpHeader("x-reply", "ok")), bytes),
                EffectResult.Value(bytes),
                EffectResult.Value(null),
                EffectResult.Value(byteArrayOf()),
                EffectResult.Value(bytes),
                EffectResult.Keys(listOf("n2", "other", "n1")),
                EffectResult.Failed(FailureReason.Io, "disk full"),
                EffectResult.Failed(FailureReason.Timeout, ""),
                EffectResult.Now(LocalDate.of(2026, 12, 24), LocalTime.of(14, 30)),
            )
        val responses = mutableListOf<JsonElement>()
        val transport =
            object : Transport {
                override fun start() = fixture("effects").encodeToByteArray()

                override fun dispatch(event: ByteArray) = error("not used")

                override fun resolve(response: ByteArray): ByteArray {
                    responses += json.parseToJsonElement(response.decodeToString())
                    return """{"patches":[],"effects":[],"error":null}""".encodeToByteArray()
                }
            }
        val effects = mutableListOf<Effect>()

        val engine =
            Engine(transport) { effect, done ->
                effects += effect
                done(results[effects.size - 1])
            }

        // Each message gives way to the next one.
        val message = engine.message!!
        assertEquals("Note deleted" to "Undo", message.text to message.action)
        engine.close(ShortMessage(11, "Copied", null), pressed = true)
        assertEquals(message, engine.message)
        engine.close(message, pressed = true)
        assertNull(engine.message)

        assertNull(engine.failure)
        val post = effects[0] as Effect.Http
        assertEquals("POST", post.method)
        assertEquals("https://example.com/notes?q=1", post.url)
        assertEquals(
            listOf(
                HttpHeader("x-test", "yes"),
                HttpHeader("content-type", "application/octet-stream"),
            ),
            post.headers,
        )
        assertArrayEquals(bytes, post.body)
        assertEquals("a", (effects[1] as Effect.StorageRead).key)
        assertArrayEquals(bytes, (effects[2] as Effect.StorageWrite).value)
        assertEquals("a", (effects[3] as Effect.StorageDelete).key)
        assertEquals(Effect.StorageKeys, effects[5])
        assertEquals(Effect.Now, effects[8])
        assertEquals(
            json.parseToJsonElement(fixture("results")),
            kotlinx.serialization.json.JsonArray(responses),
        )
    }

    @Test
    fun keepsValuesUnderAnyKey() {
        val first = effects()
        assertNull(first.value(Effect.StorageRead("a")))
        assertEquals(emptyList<String>(), (first.result(Effect.StorageKeys) as EffectResult.Keys).keys)

        val keys = listOf("a", "A", "", "../up", "a/b.c%20+", "ཀ་ཁ", "é", "e\u0301")
        for (key in keys) {
            assertNull(first.value(Effect.StorageWrite(key, key.encodeToByteArray())))
        }

        // As after a restart.
        val second = effects()
        for (key in keys) assertEquals(key, second.value(Effect.StorageRead(key)))
        val stored = (second.result(Effect.StorageKeys) as EffectResult.Keys).keys
        assertEquals(keys.toSet(), stored.toSet())
        assertEquals("a", second.value(Effect.StorageDelete("a")))
        assertNull(second.value(Effect.StorageDelete("a")))
        assertEquals("A", second.value(Effect.StorageRead("A")))
    }

    @Test
    fun aLaterWriteWins() {
        val effects = effects()
        repeat(200) { effects.run(Effect.StorageWrite("n", "$it".encodeToByteArray())) {} }
        assertEquals("199", effects.value(Effect.StorageRead("n")))
    }

    @Test
    fun aWriteThatFailsIsReported() {
        val result = effects().result(Effect.StorageWrite("k".repeat(300), bytes))
        assertEquals(FailureReason.Io, (result as EffectResult.Failed).reason)
    }

    @Test
    fun sendsTheRequestAndGivesAnyStatus() {
        MockWebServer().use { server ->
            server.enqueue(
                MockResponse().setResponseCode(404).setHeader("x-reply", "ok").setBody(Buffer().write(bytes))
            )
            val url = server.url("/notes").toString()
            val request = Effect.Http("PATCH", url, listOf(HttpHeader("x-test", "yes")), bytes)

            val response = effects().result(request) as EffectResult.Response

            assertEquals(404, response.status)
            assertTrue(HttpHeader("x-reply", "ok") in response.headers)
            assertArrayEquals(bytes, response.body)
            val received = server.takeRequest()
            assertEquals("PATCH", received.method)
            assertEquals("yes", received.getHeader("x-test"))
            assertArrayEquals(bytes, received.body.readByteArray())
        }
    }

    @Test
    fun saysWhyARequestFailed() {
        fun reason(method: String, url: String, body: ByteArray = byteArrayOf()) =
            (effects().result(Effect.Http(method, url, emptyList(), body)) as EffectResult.Failed)
                .reason

        assertEquals(FailureReason.Url, reason("GET", "ftp://example.com"))
        MockWebServer().use { server ->
            server.enqueue(MockResponse().setSocketPolicy(SocketPolicy.DISCONNECT_AT_START))
            val url = server.url("/").toString()
            assertEquals(FailureReason.Io, reason("GET", url))
            assertEquals(FailureReason.Io, reason("GET", url, bytes))
        }
    }

    @Test
    fun aPostCanBeEmpty() {
        MockWebServer().use { server ->
            server.enqueue(MockResponse())
            val post = Effect.Http("POST", server.url("/").toString(), emptyList(), byteArrayOf())
            assertEquals(200, (effects().result(post) as EffectResult.Response).status)
        }
    }
}
