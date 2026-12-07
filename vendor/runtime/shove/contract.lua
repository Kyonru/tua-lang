-- Compiler-only declarations for the bundled Shöve 1.0.7 module.
---@alias ShoveResizeCallback fun(width: number, height: number)

---@class ShoveMetrics
---@field viewport_width number
---@field viewport_height number
---@field screen_width number
---@field screen_height number
---@field rendered_width number
---@field rendered_height number
---@field scale_x number
---@field scale_y number
---@field offset_x number
---@field offset_y number
---@field fitMethod string
---@field renderMode string
---@field scalingFilter string
---@field layers any
---@field specialLayerUsage any
---@field global_effects_count number

---@class ShoveProfiler
---@field init fun(module: any): boolean
---@field renderOverlay fun()
---@field keypressed fun(key: string)
---@field gamepadpressed fun(joystick: Joystick, button: string)
---@field touchpressed fun(id: any, x: number, y: number)
---@field registerParticleSystem fun(system: ParticleSystem): boolean
---@field unregisterParticleSystem fun(system: ParticleSystem): boolean
---@field config any
---@field state any
---@field metrics any

---@class ShoveInitOptions
---@field fitMethod? "aspect"|"pixel"|"stretch"|"none" Scaling method
---@field renderMode? "direct"|"layer" Rendering approach
---@field scalingFilter? "nearest"|"linear" Scaling filter for textures

---@class ShoveLayerOptions
---@field zIndex? number Z-order index (optional)
---@field visible? boolean Whether layer is visible (default: true)
---@field stencil? boolean Whether layer supports stencil operations (default: false)
---@field effects? Shader[] Effects to apply to the layer (optional)
---@field blendMode? string Blend mode for the layer (default: "alpha")
---@field blendAlphaMode? string Alpha blend mode (default: "alphamultiply")

---@class ShoveLayer
---@field name string Layer name
---@field zIndex number Z-order position (lower numbers draw first)
---@field canvas Canvas|nil Canvas for drawing
---@field visible boolean Whether layer is visible
---@field stencil boolean Whether layer supports stencil operations
---@field effects Shader[] Array of shader effects to apply
---@field blendMode string Blend mode for the layer
---@field maskLayer string|nil Name of layer to use as mask
---@field maskLayerRef ShoveLayer|nil Direct reference to mask layer
---@field isSpecial boolean Whether this is a special internal layer

---@param width number Viewport width
---@param height number Viewport height
---@param settingsTable? ShoveInitOptions Configuration options
local function setResolution(width, height, settingsTable) end

---@param width number Window width
---@param height number Window height
---@param flags? any Window flags (resizable, fullscreen, etc.)
---@return boolean success Whether the mode was set successfully
---@return string|nil error Error message if unsuccessful
local function setWindowMode(width, height, flags) end

---@param width number Window width
---@param height number Window height
---@param flags? any Window flags (resizable, fullscreen, etc.)
---@return boolean success Whether the mode was updated successfully
---@return string|nil error Error message if unsuccessful
local function updateWindowMode(width, height, flags) end

---@return boolean
local function beginDraw() end

---@param globalEffects? Shader[]|nil Optional effects to apply globally
---@return boolean success Whether drawing was ended successfully
local function endDraw(globalEffects) end

---@param layerName string Layer name
---@param options? ShoveLayerOptions Layer configuration options
---@return ShoveLayer layer The created layer
local function createLayer(layerName, options) end

---@param layerName string Layer name
---@return boolean success Whether layer was removed
local function removeLayer(layerName) end

---@param layerName string Layer name
---@return boolean exists Whether the layer exists
local function hasLayer(layerName) end

---@param layerName string Layer name
---@param blendMode string Blend mode to use
---@param blendAlphaMode? string Blend alpha mode (default: "alphamultiply")
---@return boolean success Whether the blend mode was set
local function setLayerBlendMode(layerName, blendMode, blendAlphaMode) end

---@param layerName string Layer name
---@return string|nil blendMode Current blend mode
---@return string|nil blendAlphaMode Current blend alpha mode
local function getLayerBlendMode(layerName) end

---@param layerName string Layer name
---@param zIndex number Z-order position
---@return boolean success Whether the layer order was changed
local function setLayerOrder(layerName, zIndex) end

---@param layerName string Layer name
---@return number|nil zIndex Z-order position, or nil if layer doesn't exist
local function getLayerOrder(layerName) end

---@param layerName string Layer name
---@return boolean success Whether the layer visibility was changed
local function showLayer(layerName) end

---@param layerName string Layer name
---@return boolean success Whether the layer visibility was changed
local function hideLayer(layerName) end

---@param layerName string Layer name
---@return boolean|nil isVisible Whether the layer is visible, or nil if layer doesn't exist
local function isLayerVisible(layerName) end

---@param layerName string Layer name
---@return string|nil maskName Name of the mask layer, or nil if no mask or layer doesn't exist
local function getLayerMask(layerName) end

---@param layerName string Layer name
---@param maskName? string|nil Name of layer to use as mask, or nil to clear mask
---@return boolean success Whether the mask was set
local function setLayerMask(layerName, maskName) end

---@param layerName string Layer name
---@return boolean success Whether the canvas was released
local function releaseLayerCanvas(layerName) end

---@param layerName string Layer name
---@return boolean hasCanvas Whether the layer has a canvas allocated
local function hasLayerCanvas(layerName) end

---@param layerName string Layer name
---@return boolean success Whether the layer was activated
local function beginLayer(layerName) end

---@return boolean success Whether the layer was deactivated
local function endLayer() end

---@param globalEffects? Shader[]|nil Optional effects to apply globally for this draw
---@param applyPersistentEffects? boolean|nil Whether to apply persistent global effects (default: false)
---@return boolean success Whether compositing was performed
local function drawComposite(globalEffects, applyPersistentEffects) end

---@param layerName string Layer name
---@param drawFunc fun() Callback function to execute for drawing
---@return boolean success Whether drawing was performed
local function drawOnLayer(layerName, drawFunc) end

---@param layerName string Layer name
---@param effect Shader Shader effect to add
---@return boolean success Whether the effect was added
local function addEffect(layerName, effect) end

---@param layerName string Layer name
---@param effect Shader Shader effect to remove
---@return boolean success Whether the effect was removed
local function removeEffect(layerName, effect) end

---@param layerName string Layer name
---@return boolean success Whether effects were cleared
local function clearEffects(layerName) end

---@param effect Shader Shader effect to add globally
---@return boolean success Whether the effect was added
local function addGlobalEffect(effect) end

---@param effect Shader Shader effect to remove
---@return boolean success Whether the effect was removed
local function removeGlobalEffect(effect) end

---@return boolean success Whether effects were cleared
local function clearGlobalEffects() end

---@param x number Screen X coordinate
---@param y number Screen Y coordinate
---@return boolean inside Whether coordinates are inside viewport
---@return number viewX Viewport X coordinate
---@return number viewY Viewport Y coordinate
local function screenToViewport(x, y) end

---@param x number Viewport X coordinate
---@param y number Viewport Y coordinate
---@return number screenX Screen X coordinate
---@return number screenY Screen Y coordinate
local function viewportToScreen(x, y) end

---@return boolean inside Whether mouse is inside viewport
---@return number mouseX Viewport X coordinate
---@return number mouseY Viewport Y coordinate
local function mouseToViewport() end

---@param width number New window width
---@param height number New window height
local function resize(width, height) end

---@return number width Viewport width
local function getViewportWidth() end

---@return number height Viewport height
local function getViewportHeight() end

---@return number width Viewport width
---@return number height Viewport height
local function getViewportDimensions() end

---@return number x Left position
---@return number y Top position
---@return number width Width in screen pixels
---@return number height Height in screen pixels
local function getViewport() end

---@param x number Screen X coordinate
---@param y number Screen Y coordinate
---@return boolean inside Whether coordinates are inside viewport
local function isInViewport(x, y) end

---@return "aspect"|"pixel"|"stretch"|"none" fitMethod Current fit method
local function getFitMethod() end

---@param method "aspect"|"pixel"|"stretch"|"none" New fit method
---@return boolean success Whether the method was set
local function setFitMethod(method) end

---@return "direct"|"layer" renderMode Current render mode
local function getRenderMode() end

---@param mode "direct"|"layer" New render mode
---@return boolean success Whether the mode was set
local function setRenderMode(mode) end

---@return "nearest"|"linear" scalingFilter Current scaling filter
local function getScalingFilter() end

---@param filter "nearest"|"linear" New scaling filter
---@return boolean success Whether the filter was set
local function setScalingFilter(filter) end

---@return ShoveResizeCallback|nil callback The current resize callback or nil if none is set
local function getResizeCallback() end

---@param callback? ShoveResizeCallback|nil Function to call after each resize, or nil to clear
---@return boolean success Whether the callback was set successfully
local function setResizeCallback(callback) end

---@return ShoveMetrics
local function getState() end

---@type ShoveProfiler
local profiler = {}

return {
  profiler = profiler,
  _VERSION = { major = 1, minor = 0, patch = 7, string = "1.0.7" },
  BLEND = {
    ALPHA = "alpha",
    REPLACE = "replace",
    SCREEN = "screen",
    ADD = "add",
    SUBTRACT = "subtract",
    MULTIPLY = "multiply",
    LIGHTEN = "lighten",
    DARKEN = "darken",
  },
  ALPHA = { MULTIPLY = "alphamultiply", PREMULTIPLIED = "premultiplied" },
  setResolution = setResolution,
  setWindowMode = setWindowMode,
  updateWindowMode = updateWindowMode,
  beginDraw = beginDraw,
  endDraw = endDraw,
  createLayer = createLayer,
  removeLayer = removeLayer,
  hasLayer = hasLayer,
  setLayerBlendMode = setLayerBlendMode,
  getLayerBlendMode = getLayerBlendMode,
  setLayerOrder = setLayerOrder,
  getLayerOrder = getLayerOrder,
  showLayer = showLayer,
  hideLayer = hideLayer,
  isLayerVisible = isLayerVisible,
  getLayerMask = getLayerMask,
  setLayerMask = setLayerMask,
  releaseLayerCanvas = releaseLayerCanvas,
  hasLayerCanvas = hasLayerCanvas,
  beginLayer = beginLayer,
  endLayer = endLayer,
  drawComposite = drawComposite,
  drawOnLayer = drawOnLayer,
  addEffect = addEffect,
  removeEffect = removeEffect,
  clearEffects = clearEffects,
  addGlobalEffect = addGlobalEffect,
  removeGlobalEffect = removeGlobalEffect,
  clearGlobalEffects = clearGlobalEffects,
  screenToViewport = screenToViewport,
  viewportToScreen = viewportToScreen,
  mouseToViewport = mouseToViewport,
  resize = resize,
  getViewportWidth = getViewportWidth,
  getViewportHeight = getViewportHeight,
  getViewportDimensions = getViewportDimensions,
  getViewport = getViewport,
  isInViewport = isInViewport,
  getFitMethod = getFitMethod,
  setFitMethod = setFitMethod,
  getRenderMode = getRenderMode,
  setRenderMode = setRenderMode,
  getScalingFilter = getScalingFilter,
  setScalingFilter = setScalingFilter,
  getResizeCallback = getResizeCallback,
  setResizeCallback = setResizeCallback,
  getState = getState,
}
