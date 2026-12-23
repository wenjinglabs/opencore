package io.opencore.core

internal object Json {
    fun str(value: String): String = buildString {
        append('"')
        for (ch in value) {
            when (ch) {
                '"' -> append("\\\"")
                '\\' -> append("\\\\")
                '\n' -> append("\\n")
                '\r' -> append("\\r")
                '\t' -> append("\\t")
                else -> if (ch < ' ') append("\\u%04x".format(ch.code)) else append(ch)
            }
        }
        append('"')
    }

    fun array(values: List<String>): String = values.joinToString(",", "[", "]") { str(it) }

    fun obj(entries: List<Pair<String, String>>): String =
        entries.joinToString(",", "{", "}") { (key, value) -> "${str(key)}:$value" }
}
