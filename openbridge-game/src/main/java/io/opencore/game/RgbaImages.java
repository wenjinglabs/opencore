package io.opencore.game;

import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

/** Resolve public APIs once. Use normal NativeImage allocation/close and checked pixel
 * setters. The cache never handles raw addresses or owns a game's native image. */
final class RgbaImages {
    private final MethodHandle create, setColor, copy, width, height, close;

    RgbaImages(Class<?> type) throws ReflectiveOperationException {
        MethodHandles.Lookup lookup = MethodHandles.publicLookup();
        create = lookup.findConstructor(type, MethodType.methodType(void.class,
                int.class, int.class, boolean.class)).asType(MethodType.methodType(
                Object.class, int.class, int.class, boolean.class));
        MethodType put = MethodType.methodType(void.class, int.class, int.class, int.class);
        setColor = lookup.findVirtual(type, "method_4305", put)
                .asType(put.insertParameterTypes(0, Object.class));
        copy = getter(lookup, type, "method_48463", int[].class);
        width = getter(lookup, type, "method_4307", int.class);
        height = getter(lookup, type, "method_4323", int.class);
        close = getter(lookup, type, "close", void.class);
    }

    private static MethodHandle getter(MethodHandles.Lookup lookup, Class<?> image,
            String name, Class<?> result) throws ReflectiveOperationException {
        return lookup.findVirtual(image, name, MethodType.methodType(result))
                .asType(MethodType.methodType(result, Object.class));
    }

    int[] capture(AssetStore.Tile tile, Object image) throws Throwable {
        if (tile.width() != (int) width.invokeExact(image)
                || tile.height() != (int) height.invokeExact(image)) return null;
        return (int[]) copy.invokeExact(image);
    }

    Object restore(AssetStore.Tile tile, int[] rgba) throws Throwable {
        if (!tile.valid() || rgba.length != tile.width() * tile.height()) return null;
        Object image = (Object) create.invokeExact(tile.width(), tile.height(), false);
        boolean complete = false;
        try {
            int offset = 0;
            for (int y = 0; y < tile.height(); y++) {
                for (int x = 0; x < tile.width(); x++) {
                    setColor.invokeExact(image, x, y, rgba[offset++]);
                }
            }
            complete = true;
            return image;
        } finally {
            if (!complete) close.invokeExact(image);
        }
    }
}
