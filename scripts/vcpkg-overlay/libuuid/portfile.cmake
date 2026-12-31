# Overlay port. The stock port downloads libuuid from sourceforge.net, which is often unreachable
# (and blocked in some CI sandboxes). This one only provides the CMake package that stduuid asks for
# (unofficial-libuuid, target unofficial::UUID::uuid) and points it at the system libuuid
# (apt: uuid-dev, part of util-linux).
set(VCPKG_POLICY_EMPTY_INCLUDE_FOLDER enabled)
set(VCPKG_POLICY_EMPTY_PACKAGE enabled)
file(MAKE_DIRECTORY "${CURRENT_PACKAGES_DIR}/share/unofficial-libuuid")
file(WRITE "${CURRENT_PACKAGES_DIR}/share/unofficial-libuuid/unofficial-libuuid-config.cmake" [[
find_path(_MXL_UUID_INCLUDE uuid/uuid.h REQUIRED)
find_library(_MXL_UUID_LIB uuid REQUIRED)
if(NOT TARGET unofficial::UUID::uuid)
  add_library(unofficial::UUID::uuid UNKNOWN IMPORTED)
  set_target_properties(unofficial::UUID::uuid PROPERTIES
    IMPORTED_LOCATION "${_MXL_UUID_LIB}"
    INTERFACE_INCLUDE_DIRECTORIES "${_MXL_UUID_INCLUDE}")
endif()
]])
file(WRITE "${CURRENT_PACKAGES_DIR}/share/${PORT}/copyright" "System libuuid (util-linux, BSD-3-Clause); this overlay only wraps it.\n")
