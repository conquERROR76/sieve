# WorkManager opens its Room database by reflection (WorkDatabase_Impl.<init>()).
# room-runtime 2.6.1 only ships "-keep class * extends androidx.room.RoomDatabase".
# R8 no longer keeps the default constructor implicitly for such a rule, so without
# this the app dies in androidx.startup before the first screen (v1.1.0 crash).
-keep class * extends androidx.room.RoomDatabase { <init>(); }
