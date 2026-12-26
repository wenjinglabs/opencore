package io.opencore.core

import android.content.Context
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** Relative filenames and JSON Pointer keys approved by the host. */
typealias ModConfigSelection = Map<String, List<String>>

/** Offline editor for one installed game. Templates are trusted local defaults only. */
class ModConfigs(
    context: Context, private val versionId: String, gameDirectory: File? = null,
    templates: Map<String, String> = emptyMap(),
) {
    data class Field(
        val key: String, val kind: String, val value: Any, val min: Double?, val max: Double?,
        val choices: List<String>, val description: String,
    )
    data class Document(val file: String, val revision: String, val fromTemplate: Boolean, val fields: List<Field>)
    data class Change(val file: String, val key: String, val action: String, val current: Any, val incoming: Any)

    private val root = context.filesDir.absolutePath
    private val game = gameDirectory?.absolutePath.orEmpty()
    private val defaults = JSONObject(templates).toString()
    private suspend fun call(op: String, vararg args: Pair<String, Any>): String = GameHealth.io.withLock {
        withContext(Dispatchers.IO) {
            if (op == "update" || op == "apply") check(!GameHealth.active.get()) { "[CONFIG_BUSY] Game active" }
            Native.nativeModConfigs(root, versionId, game, defaults, JSONObject(mapOf("op" to op, *args)).toString())
        }
    }

    private fun JSONArray.strings() = List(length()) { getString(it) }
    private fun <T> JSONArray.rows(decode: JSONObject.() -> T) = List(length()) { getJSONObject(it).decode() }
    private fun JSONObject.bound(key: String) = if (isNull(key)) null else getDouble(key)
    private fun document(json: String) = JSONObject(json).run {
        Document(getString("file"), getString("revision"), getBoolean("fromTemplate"), getJSONArray("fields").rows {
            Field(getString("key"), getString("kind"), get("value"), bound("min"), bound("max"),
                getJSONArray("choices").strings(), getString("description"))
        })
    }

    suspend fun listFiles(): List<String> = JSONArray(call("list")).strings()
    suspend fun read(file: String): Document = document(call("read", "file" to file))
    suspend fun update(doc: Document, changes: Map<String, Any>): Document =
        document(call("update", "file" to doc.file, "revision" to doc.revision, "changes" to changes))
    suspend fun exportPreset(packId: String, revision: Long, selection: ModConfigSelection): String =
        call("export", "pack" to packId, "revision" to revision, "selection" to selection)

    suspend fun previewPreset(packId: String, preset: String, allowed: ModConfigSelection, replaceLocal: Boolean = false) =
        sync("preview", packId, preset, allowed, replaceLocal)
    suspend fun applyPreset(packId: String, preset: String, allowed: ModConfigSelection, replaceLocal: Boolean = false) =
        sync("apply", packId, preset, allowed, replaceLocal)
    private suspend fun sync(op: String, pack: String, preset: String, allowed: ModConfigSelection, replace: Boolean) =
        JSONArray(call(op, "pack" to pack, "preset" to preset, "allowed" to allowed, "replace" to replace)).rows {
            Change(getString("file"), getString("key"), getString("action"), get("current"), get("incoming"))
        }
}
