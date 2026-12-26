package io.opencore.openbridge

/** Package-private provider in the Android ART process used by ArtBridge. */
internal class DefaultBridgeProvider(
    private val host: AndroidModuleHost,
    private val request: (String) -> Unit,
) : BridgeProvider {
    override fun supports(capability: String): Boolean {
        if (host.handler(capability) == null) request(capability)
        return ready(capability)
    }

    private fun ready(capability: String): Boolean = when (capability) {
        Capability.DISPLAY -> host.handler(capability) is DisplayHandler
        Capability.SENSORS -> host.handler(capability) is SensorHandler
        Capability.INPUT -> host.handler(capability) is InputHandler
        Capability.AUDIO -> host.handler(capability) is AudioHandler
        Capability.CAMERA -> host.handler(capability) is CameraHandler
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

    override fun requestPermissions(permissions: Array<String>, callback: PermissionCallback) {
        host.requestPermissions(permissions) { granted -> callback.onResult(granted) }
    }

    override fun openMicrophone(
        listener: AudioListener,
        sampleRate: Int,
        channels: Int,
    ): AudioHandle {
        if (!supports(Capability.AUDIO)) {
            throw BridgeException(BridgeException.NOT_AVAILABLE, "audio capability is not available")
        }
        return (host.handler(Capability.AUDIO) as AudioHandler).openMicrophone(
            listener,
            sampleRate,
            channels,
        )
    }

    override fun cameraInfo(): List<CameraInfo> {
        if (!supports(Capability.CAMERA)) {
            throw BridgeException(BridgeException.NOT_AVAILABLE, "camera capability is not available")
        }
        return (host.handler(Capability.CAMERA) as CameraHandler).cameraInfo()
    }

    override fun takePhoto(cameraId: String, callback: PhotoCallback) {
        if (!supports(Capability.CAMERA)) {
            throw BridgeException(BridgeException.NOT_AVAILABLE, "camera capability is not available")
        }
        (host.handler(Capability.CAMERA) as CameraHandler).takePhoto(cameraId, callback)
    }
}
