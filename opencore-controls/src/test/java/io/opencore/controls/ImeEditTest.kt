package io.opencore.controls

import org.junit.Assert.assertEquals
import org.junit.Test

class ImeEditTest {
    private fun send(old:String,new:String):String {
        val points=old.codePoints().toArray().toMutableList()
        emitTextChange(old,new,{points.removeAt(points.lastIndex)},{points.add(it)})
        return String(points.toIntArray(),0,points.size)
    }
    @Test fun completeCompositionAndMiddleEdits() {
        assertEquals("hello",send("hel","hello"))
        assertEquals("你好，世界",send("你，世界","你好，世界"))
        assertEquals("😄abc",send("😃abc","😄abc"))
        assertEquals("",send("🌏",""))
        assertEquals("hello",send("hello","hello"))
    }
}
