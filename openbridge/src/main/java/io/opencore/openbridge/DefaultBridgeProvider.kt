package io.opencore.openbridge

/** Package-private provider in the Android ART process used by ArtBridge. */
internal class DefaultBridgeProvider(
    private val host: AndroidModuleHost,
) : BridgeProvider {
    override fun supports(capability: String): Boolean = when (capability) {
        Capability.DISPLAY -> host.handler(capability) is DisplayHandler
        Capability.SENSORS -> host.handler(capability) is SensorHandler
        Capability.INPUT -> host.handler(capability) is InputHandler
        else -> host.handler(capability) != null
    }

    override fun displayInfo(): DisplayInfo {
        if (!supports(Capability.DISPLAY)) {
            throw BridgeException(BridgeException.NOT_AVAILABLE, "display capability is not available")
        }
        return (host.handler(Capability.DISPLAY) as DisplayHandler).displayInfo()
    }

    override fun openSensors(listener: SensorListener, vararg types: SensorType): SensorHandle {
        if (!supports(Capability.SENSORS)) {
            throw BridgeException(BridgeException.NOT_AVAILABLE, "sensor capability is not available")
        }
        return (host.handler(Capability.SENSORS) as SensorHandler).openSensors(listener, *types)
    }

    override fun inputDevices(): List<InputDeviceInfo> {
        if (!supports(Capability.INPUT)) {
            throw BridgeException(BridgeException.NOT_AVAILABLE, "input capability is not available")
        }
        return (host.handler(Capability.INPUT) as InputHandler).inputDevices()
    }

    override fun hasVibrator(): Boolean {
        if (!supports(Capability.INPUT)) {
            throw BridgeException(BridgeException.NOT_AVAILABLE, "input capability is not available")
        }
        return (host.handler(Capability.INPUT) as InputHandler).hasVibrator()
    }

    override fun vibrate(durationMs: Long, amplitude: Int) {
        if (!supports(Capability.INPUT)) {
            throw BridgeException(BridgeException.NOT_AVAILABLE, "input capability is not available")
        }
        (host.handler(Capability.INPUT) as InputHandler).vibrate(durationMs, amplitude)
    }
}
