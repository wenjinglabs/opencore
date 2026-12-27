package io.opencore.plugins

import io.opencore.agent.*
import kotlinx.serialization.json.*

internal sealed interface Instruction
internal class Call(val tool: String, val args: JsonObject, val function: Boolean = false) : Instruction {
    init {
        require(toolName.matches(tool) && args.size <= 32 && args.keys.all(fieldName::matches))
        for (arg in args.values) when (arg) {
            is JsonObject -> {
                require(arg.size == 1 && arg.keys.single() in setOf("input", "previous", "var"))
                require(fieldName.matches(arg.string(arg.keys.single())))
            }
            is JsonPrimitive -> require(arg !== JsonNull && arg.content.length <= 8192)
            else -> throw IllegalArgumentException("Invalid argument value")
        }
    }
}
private class Let(val key: String, val expr: JsonElement) : Instruction
private class Return(val expr: JsonElement) : Instruction
private class Inspect(val kind: String) : Instruction
private class Branch(val left: JsonElement, val op: String, val right: JsonElement) : Instruction
private object Otherwise : Instruction
private object End : Instruction

private fun expr(text: String): JsonElement {
    val parts = text.split('.', limit = 2)
    if (parts.size == 2 && parts[0] in setOf("input", "previous", "var") && fieldName.matches(parts[1]))
        return buildJsonObject { put(parts[0], parts[1]) }
    val obj = Schema.parseObject("""{"v":$text}""")
    require(obj.size == 1)
    val v = obj["v"]
    require(v is JsonPrimitive && v !== JsonNull)
    return v
}

/** Straight-line script with conditionals. No loops, imports, reflection or dynamic tool names. */
internal fun compileScript(text: String): List<Instruction> {
    require(text.length <= 8192)
    val stack = mutableListOf<Boolean>()
    val lines = text.lineSequence().map { it.trim() }.filter { it.isNotBlank() && !it.startsWith("#") }.toList()
    require(lines.size in 1..64)
    val ops = lines.map { line ->
        val rest = line.substringAfter(' ', "").trim()
        when (line.substringBefore(' ')) {
            "call", "function" -> Call(rest.substringBefore(' '), Schema.parseObject(rest.substringAfter(' ', "{}")),
                function = line.startsWith("function "))
            "agent" -> {
                require(rest in setOf("tools", "functions", "audit"))
                Inspect(rest)
            }
            "let" -> {
                val key = rest.substringBefore('=').trim()
                require(fieldName.matches(key))
                Let(key, expr(rest.substringAfter('=', "").trim()))
            }
            "if" -> {
                require(stack.size < 8)
                stack.add(false)
                val parts = rest.split(Regex("\\s+"), limit = 3)
                require(parts.size == 3 && parts[1] in setOf("==", "!=", "<", ">", "<=", ">="))
                Branch(expr(parts[0]), parts[1], expr(parts[2]))
            }
            "else" -> {
                require(rest.isEmpty() && stack.lastOrNull() == false)
                stack[stack.lastIndex] = true
                Otherwise
            }
            "end" -> {
                require(rest.isEmpty() && stack.isNotEmpty())
                stack.removeAt(stack.lastIndex)
                End
            }
            "return" -> Return(expr(rest))
            else -> throw IllegalArgumentException("Unsupported instruction")
        }
    }
    require(stack.isEmpty() && ops.count { it is Call } <= 16)
    return ops
}

internal suspend fun Action.execute(session: AgentSession, inputs: JsonObject): AgentResult {
    var last = JsonObject(emptyMap())
    val vars = mutableMapOf<String, JsonPrimitive>()
    fun resolve(value: JsonElement): JsonPrimitive {
        if (value is JsonPrimitive) return value
        val (source, key) = value.jsonObject.entries.single()
        val from = when (source) {
            "input" -> inputs
            "previous" -> last
            else -> vars
        }
        val result = from[key.jsonPrimitive.content]
        require(result is JsonPrimitive && result !== JsonNull)
        return result
    }
    fun test(op: Branch): Boolean {
        val a = resolve(op.left)
        val b = resolve(op.right)
        if (op.op == "==") return a == b
        if (op.op == "!=") return a != b
        require(!a.isString && !b.isString)
        val cmp = requireNotNull(a.doubleOrNull).compareTo(requireNotNull(b.doubleOrNull))
        return when (op.op) {
            ">" -> cmp > 0
            "<" -> cmp < 0
            ">=" -> cmp >= 0
            else -> cmp <= 0
        }
    }
    val stack = mutableListOf<Boolean>()
    return try {
        for (op in steps) {
            val active = false !in stack
            when {
                op is Branch -> stack.add(active && test(op))
                op === Otherwise -> stack[stack.lastIndex] = !stack.last()
                op === End -> stack.removeAt(stack.lastIndex)
                !active -> continue
                op is Inspect -> {
                    val names = when (op.kind) {
                        "audit" -> session.audit().map { it.tool + " " + (it.error?.name ?: "OK") }
                        "functions" -> session.tools().map { it.functionName }
                        else -> session.tools().map { it.name }
                    }
                    last = buildJsonObject {
                        put("count", names.size)
                        put("message", names.joinToString(", "))
                    }
                }
                op is Call -> {
                    val args = JsonObject(op.args.mapValues { resolve(it.value) })
                    val result = if (op.function) session.callFunction(op.tool.replace('.', '_'), args.toString())
                        else session.call(op.tool, args)
                    if (!result.ok) return result
                    last = result.value
                }
                op is Let -> vars[op.key] = resolve(op.expr)
                op is Return -> return AgentResult(buildJsonObject { put("message", resolve(op.expr)) })
            }
        }
        AgentResult(last)
    } catch (_: IllegalArgumentException) {
        AgentResult(error = AgentError.INVALID_ARGUMENTS)
    }
}
