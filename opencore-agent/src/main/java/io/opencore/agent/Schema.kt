package io.opencore.agent

import kotlinx.serialization.json.*

internal val EMPTY = JsonObject(emptyMap())
internal val IDENTIFIER = Regex("[a-zA-Z0-9_-]{1,64}")
private val NUMBER = Regex("-?(0|[1-9][0-9]*)(\\.[0-9]+)?([Ee][+-]?[0-9]+)?")

/** Bound nesting before allocating a JSON tree. Also reject non-JSON bare literals. */
internal fun parseJson(text: String, limit: Int = 65_536, maxDepth: Int = 32): JsonElement {
    require(text.length <= limit)
    var depth = 0
    var quoted = false
    var escaped = false
    for (c in text) {
        if (quoted) {
            require(c >= ' ')
            if (escaped) escaped = false
            else if (c == '\\') escaped = true
            else if (c == '"') quoted = false
        } else when (c) {
            '"' -> quoted = true
            '{', '[' -> require(++depth <= maxDepth)
            '}', ']' -> require(--depth >= 0)
        }
    }
    require(depth == 0 && !quoted)
    fun valid(element: JsonElement): Boolean = when (element) {
        is JsonObject -> element.values.all(::valid)
        is JsonArray -> element.all(::valid)
        is JsonPrimitive -> element.isString || element.content in listOf("true", "false", "null") ||
            (element.content.length <= 128 && NUMBER.matches(element.content) && element.doubleOrNull?.isFinite() == true)
    }
    return Json.parseToJsonElement(text).also { require(valid(it)) }
}

/** The same constraint defines the exported JSON Schema and runtime validation. */
class Schema private constructor(
    private val shape: JsonObject,
    private val check: (JsonElement) -> Boolean,
) {
    fun json(): JsonObject = Json.parseToJsonElement(shape.toString()).jsonObject
    fun accepts(value: JsonElement): Boolean = check(value)
    internal val isObject get() = shape["type"] == JsonPrimitive("object")

    companion object {
        /** Bounded JSON input for hosts sharing the tool argument format. */
        fun parseObject(text: String): JsonObject =
            parseJson(text) as? JsonObject ?: throw IllegalArgumentException("Expected an object")

        fun obj(vararg properties: Pair<String, Schema>, optional: Set<String> = emptySet()): Schema {
            val fields = properties.toMap()
            require(fields.size == properties.size && fields.keys.all(IDENTIFIER::matches))
            require(fields.keys.containsAll(optional))
            val required = fields.keys - optional
            return Schema(buildJsonObject {
                put("type", "object")
                put("additionalProperties", false)
                put("properties", JsonObject(fields.mapValues { it.value.shape }))
                put("required", JsonArray(required.map(::JsonPrimitive)))
            }) { value ->
                value is JsonObject && value.keys.containsAll(required) &&
                    value.all { (key, v) -> fields[key]?.accepts(v) == true }
            }
        }

        fun text(max: Int = 256, min: Int = 0): Schema {
            require(min >= 0 && max in min..65536)
            return Schema(buildJsonObject {
                put("type", "string")
                put("minLength", min)
                put("maxLength", max)
            }) { it is JsonPrimitive && it.isString && it.content.codePointCount(0, it.content.length) in min..max }
        }

        fun choice(values: Collection<String>): Schema {
            val allowed = values.toSet()
            require(allowed.isNotEmpty() && allowed.all { it.length <= 1024 })
            return Schema(buildJsonObject {
                put("type", "string")
                put("enum", JsonArray(allowed.map(::JsonPrimitive)))
            }) { it is JsonPrimitive && it.isString && it.content in allowed }
        }

        fun bool() = Schema(buildJsonObject { put("type", "boolean") }) {
            it is JsonPrimitive && !it.isString && it.booleanOrNull != null
        }

        fun integer(min: Long = Int.MIN_VALUE.toLong(), max: Long = Int.MAX_VALUE.toLong()): Schema {
            require(min <= max)
            return Schema(buildJsonObject {
                put("type", "integer")
                put("minimum", min)
                put("maximum", max)
            }) { it is JsonPrimitive && !it.isString && it.longOrNull?.let { n -> n in min..max } == true }
        }

        fun number(min: Double, max: Double): Schema {
            require(min.isFinite() && max.isFinite() && min <= max)
            return Schema(buildJsonObject {
                put("type", "number")
                put("minimum", min)
                put("maximum", max)
            }) { it is JsonPrimitive && !it.isString && it.doubleOrNull?.let { n -> n in min..max } == true }
        }

        fun array(item: Schema, max: Int = 128): Schema {
            require(max in 0..4096)
            return Schema(buildJsonObject {
                put("type", "array")
                put("items", item.shape)
                put("maxItems", max)
            }) { it is JsonArray && it.size <= max && it.all(item::accepts) }
        }

        fun anyOf(vararg types: Schema): Schema {
            val copy = types.toList()
            require(copy.isNotEmpty())
            return Schema(buildJsonObject { put("anyOf", JsonArray(copy.map { it.shape })) }) { v ->
                copy.any { it.accepts(v) }
            }
        }
    }
}
