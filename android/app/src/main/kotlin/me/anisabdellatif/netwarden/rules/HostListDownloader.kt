package me.anisabdellatif.netwarden.rules

import java.io.FilterInputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

object HostListDownloader {
    private const val MAX_BYTES = 20 * 1024 * 1024
    private val whitespace = Regex("\\s+")
    private val label = Regex("[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?")

    internal fun parse(lines: Sequence<String>): List<String> = buildSet {
        for (line in lines) {
            val fields = line.substringBefore('#').trim().split(whitespace)
            if (fields[0] == "0.0.0.0" || fields[0] == "127.0.0.1") {
                fields.drop(1).forEach { hostname(it)?.let(::add) }
            } else if (fields.size == 1) {
                hostname(fields[0])?.let(::add)
            }
        }
    }.toList()

    private fun hostname(value: String): String? {
        val host = value.removeSuffix(".").lowercase(Locale.ROOT)
        return host.takeIf {
            it.length <= 253 && '.' in it && it != "localhost.localdomain" &&
                !it.endsWith(".localhost") && !it.startsWith("localhost.") &&
                it.any { c -> c in 'a'..'z' } && it.split('.').all(label::matches)
        }
    }

    suspend fun download(url: String): List<String> = withContext(Dispatchers.IO) {
        val uri = URI(url)
        require(uri.scheme.equals("https", true) && uri.host != null && uri.userInfo == null)
        val connection = uri.toURL().openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 10_000
            connection.readTimeout = 10_000
            if (connection.responseCode !in 200..299 || connection.contentLengthLong > MAX_BYTES) {
                throw IOException("Host list unavailable or too large")
            }
            val bounded = object : FilterInputStream(connection.inputStream) {
                private var remaining = MAX_BYTES

                private fun consumed(count: Int): Int {
                    if (count > remaining) throw IOException("Host list exceeds 20 MB")
                    if (count > 0) remaining -= count
                    return count
                }

                override fun read(): Int = super.read().also { if (it >= 0) consumed(1) }

                override fun read(bytes: ByteArray, offset: Int, length: Int): Int =
                    consumed(super.read(bytes, offset, minOf(length, remaining + 1)))
            }
            bounded.bufferedReader().useLines { parse(it) }.also {
                if (it.isEmpty()) throw IOException("No valid domains")
            }
        } finally {
            connection.disconnect()
        }
    }
}
