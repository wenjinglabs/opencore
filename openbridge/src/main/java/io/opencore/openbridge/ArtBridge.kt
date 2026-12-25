package io.opencore.openbridge

import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/**
 * ART-side static entry points called by libopenbridge.so. The native relay
 * invokes these from the game JVM through the cached Android JavaVM.
 */
object ArtBridge {
    private val handles = ConcurrentHashMap<Int, SensorHandle>()
    private val nextHandle = AtomicInteger(0)

    @JvmStatic
    fun supports(capability: String): Boolean = try {
        OpenBridgeRuntime.provider().supports(capability)
    } catch (_: Throwable) {
        false
    }

    @JvmStatic
    fun displayInfo(): FloatArray? = try {
        val info = OpenBridgeRuntime.provider().displayInfo()
        val rates = info.supportedRefreshRatesHz
        val result = FloatArray(5 + rates.size)
        result[0] = info.widthPx.toFloat()
        result[1] = info.heightPx.toFloat()
        result[2] = info.densityDpi.toFloat()
        result[3] = info.refreshRateHz
        result[4] = rates.size.toFloat()
        for (index in rates.indices) result[5 + index] = rates[index]
        result
    } catch (_: Throwable) {
        null
    }

    @JvmStatic
    fun openSensors(typeOrdinals: IntArray): Int {
        val allTypes = SensorType.values()
        val types = ArrayList<SensorType>(typeOrdinals.size)
        for (ordinal in typeOrdinals) {
            if (ordinal !in allTypes.indices) {
                throw BridgeException(BridgeException.DEVICE_UNSUPPORTED, "unknown sensor type: $ordinal")
            }
            types += allTypes[ordinal]
        }
        val id = nextHandle.incrementAndGet()
        val listener = object : SensorListener {
            override fun onSensorChanged(sample: SensorSample) {
                nativeSensorEvent(
                    id,
                    sample.type.ordinal,
                    sample.timestampNanos,
                    sample.copyValues(),
                )
            }
        }
        val handle = OpenBridgeRuntime.provider().openSensors(listener, *types.toTypedArray())
        handles[id] = handle
        return id
    }

    @JvmStatic
    fun closeSensors(handleId: Int) {
        val handle = handles.remove(handleId) ?: return
        runCatching { handle.close() }
    }

    @JvmStatic
    fun inputDevices(): Array<String> = try {
        OpenBridgeRuntime.provider().inputDevices().map { device ->
            "${device.id}\u001f${device.name}\u001f${device.sources}\u001f${if (device.isGamepad) 1 else 0}"
        }.toTypedArray()
    } catch (_: Throwable) {
        emptyArray()
    }

    @JvmStatic
    fun hasVibrator(): Boolean = try {
        OpenBridgeRuntime.provider().hasVibrator()
    } catch (_: Throwable) {
        false
    }

    @JvmStatic
    fun vibrate(durationMs: Long, amplitude: Int): Boolean = try {
        OpenBridgeRuntime.provider().vibrate(durationMs, amplitude)
        true
    } catch (_: Throwable) {
        false
    }

    @JvmStatic
    external fun nativeSensorEvent(handle: Int, typeOrdinal: Int, timestampNanos: Long, values: FloatArray)
}
