# openbridge consumer ProGuard/R8 rules (shipped inside the AAR).
#
# Dynamic modules are compiled against the unminified openbridge-api class and
# interface names, and libopenbridge.so resolves ArtBridge methods by name.
# Keep the whole bridge surface with stable names so host minification cannot
# break either boundary.
-keep class io.opencore.openbridge.** { *; }
