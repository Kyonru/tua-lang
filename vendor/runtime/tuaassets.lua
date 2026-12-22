---Lazy LÖVE resources with independent owners and frame-budgeted preloading.
local Assets = {}
local Job = {}
Job.__index = Job

local unpackValues = table.unpack or unpack
local managers = setmetatable({}, { __mode = "k" })
local methods = {
  scope = true,
  close = true,
  isClosed = true,
  get = true,
  load = true,
  preload = true,
  reload = true,
  inspect = true,
  revision = true,
}
local kinds = {
  bmp = "image",
  exr = "image",
  hdr = "image",
  jpeg = "image",
  jpg = "image",
  pic = "image",
  png = "image",
  tga = "image",
  flac = "sound",
  mp3 = "sound",
  ogg = "sound",
  wav = "sound",
  otf = "font",
  ttf = "font",
  frag = "shader",
  fs = "shader",
  glsl = "shader",
  vert = "shader",
  vs = "shader",
  ogm = "video",
  ogv = "video",
}

local function join(root, path)
  return root == "" and path or root .. "/" .. path
end

local function relative(path, root)
  if root == "" then
    return path
  end
  return path:sub(#root + 2)
end

local function normalize(path, allowRoot)
  assert(
    type(path) == "string"
      and not path:find("\0", 1, true)
      and not path:find("\\", 1, true)
      and not path:match("^/")
      and not path:match("^%a:"),
    "expected a relative asset path"
  )
  local parts = {}
  for part in path:gmatch("[^/]+") do
    assert(part ~= "..", "asset path must stay inside its root")
    if part ~= "." then
      parts[#parts + 1] = part
    end
  end
  local normalized = table.concat(parts, "/")
  assert(allowRoot or normalized ~= "", "asset path is empty")
  return normalized
end

-- Keep this naming policy identical to the compiler's directory catalog.
local function scan(root)
  local directories, files = {}, {}
  local function visit(path)
    local members, filenames, stems, folders, leaves = {}, {}, {}, {}, {}
    local names = love.filesystem.getDirectoryItems(path)
    table.sort(names)
    for _, name in ipairs(names) do
      local full = join(path, name)
      local info = love.filesystem.getInfo(full)
      if info and info.type == "directory" then
        if visit(full) then
          folders[name] = full
        end
      elseif info and info.type == "file" then
        local stem, extension = name:match("^(.+)%.([^.]+)$")
        local kind = extension and kinds[extension:lower()]
        if kind then
          local leaf = { path = full, kind = kind, name = name, stem = stem }
          filenames[name] = true
          stems[stem] = (stems[stem] or 0) + 1
          leaves[#leaves + 1] = leaf
          files[relative(full, root)] = leaf
        end
      end
    end
    for name, full in pairs(folders) do
      members[methods[name] and name .. "/" or name] = { directory = full }
    end
    for _, leaf in ipairs(leaves) do
      local stem = leaf.stem
      local key = stems[stem] == 1
          and not methods[stem]
          and not folders[stem]
          and not filenames[stem]
          and stem
        or leaf.name
      members[key] = leaf
    end
    directories[path] = members
    return next(members) ~= nil
  end
  assert(love.filesystem.getInfo(root, "directory"), "asset directory not found: " .. root)
  visit(root)
  return directories, files
end

local loaders = {
  image = function(path)
    return love.graphics.newImage(path)
  end,
  font = function(path, size)
    return love.graphics.newFont(path, size)
  end,
  sound = function(path)
    local extension = path:match("%.([^.]+)$"):lower()
    return love.audio.newSource(
      path,
      (extension == "ogg" or extension == "mp3") and "stream" or "static"
    )
  end,
  shader = function(path)
    return love.graphics.newShader(path)
  end,
  video = function(path)
    return love.graphics.newVideo(path)
  end,
}

local function expectOpen(view)
  assert(not view.closed and not view.manager.closing, "asset owner is closed")
end

local function pack(...)
  return { n = select("#", ...), ... }
end

-- Cache arguments by value. Loader identity is a separate table key.
local function argumentKey(args)
  local parts = {}
  for index = 1, args.n do
    local value = args[index]
    local kind = type(value)
    local text
    if kind == "number" then
      assert(value == value and math.abs(value) < math.huge, "asset parameter must be finite")
      text = string.format("%.17g", value == 0 and 0 or value)
    else
      assert(
        kind == "nil" or kind == "string" or kind == "boolean",
        "asset parameters must be scalar values"
      )
      text = tostring(value)
    end
    parts[#parts + 1] = kind .. ":" .. #text .. ":" .. text
  end
  return table.concat(parts)
end

local function release(value)
  if type(value) == "table" or type(value) == "userdata" then
    if type(value.release) == "function" then
      value:release()
    end
  end
end

local function describe(message)
  local ok, text = pcall(tostring, message)
  return ok and type(text) == "string" and text or "unreadable asset error"
end

local function safelyRelease(errors, value)
  local ok, message = pcall(release, value)
  if not ok then
    errors[#errors + 1] = describe(message)
  end
end

local function process(record, value)
  local processor = record.processor
  if processor then
    local ok, message = pcall(processor, value, record.path)
    if not ok then
      pcall(release, value)
      error(message, 0)
    end
  end
  return value
end

local function createValue(record, applyProcessor)
  local value = record.loader(record.path, unpackValues(record.args, 1, record.args.n))
  assert(value ~= nil, "asset loader returned nil: " .. record.path)
  return applyProcessor and process(record, value) or value
end

local function createBase(record)
  if record.shared then
    return createValue(record, true)
  end
  if record.kind == "sound" then
    return createValue(record, false)
  end
end

local function createHolder(record, base)
  if record.shared then
    return base
  end
  if record.kind == "sound" then
    return process(record, base:clone())
  end
  return createValue(record, true)
end

local function fingerprint(path)
  local ok, bytes = pcall(love.filesystem.read, path)
  if not ok or bytes == nil then
    return false
  end
  local hashed, digest = pcall(love.data.hash, "sha256", bytes)
  return hashed and digest or false
end

local function acquire(view, path, kind, loader, args)
  expectOpen(view)
  local manager = view.manager
  assert(not manager.reloading, "cannot acquire assets during replacement")
  local id = kind == "custom" and loader or kind
  local bucket = manager.records[id]
  local key = path .. "\0" .. argumentKey(args)
  local record = bucket and bucket[key]
  if record and record.holders[view] then
    return record.holders[view].value
  end

  local fresh = record == nil
  if fresh then
    record = {
      path = path,
      kind = kind,
      loader = loader,
      args = args,
      id = id,
      key = key,
      shared = kind ~= "sound" and kind ~= "shader" and kind ~= "video",
      processor = manager.processors[kind],
      holders = {},
      count = 0,
    }
  end
  local loading = manager.loading[id]
  if not loading then
    loading = {}
    manager.loading[id] = loading
  end
  assert(not loading[key], "recursive asset load: " .. path)
  loading[key] = true
  local ok, value = pcall(function()
    if fresh then
      record.base = createBase(record)
    end
    return createHolder(record, record.base)
  end)
  loading[key] = nil
  if next(loading) == nil then
    manager.loading[id] = nil
  end
  if not ok then
    if fresh then
      pcall(release, record.base)
    end
    error(value, 0)
  end
  if view.closed or manager.closing then
    if not record.shared then
      pcall(release, value)
    end
    if fresh then
      pcall(release, record.base)
    end
    error("asset owner closed during load", 0)
  end
  if not fresh and (not manager.records[id] or manager.records[id][key] ~= record) then
    if not record.shared then
      pcall(release, value)
    end
    error("asset was released during load", 0)
  end
  if fresh then
    bucket = manager.records[id]
    if not bucket then
      bucket = {}
      manager.records[id] = bucket
    end
    manager.nextRecord = manager.nextRecord + 1
    record.serial = manager.nextRecord
    bucket[key] = record
    manager.pathRecords[path] = (manager.pathRecords[path] or 0) + 1
    if manager.dev and manager.fingerprints[path] == nil then
      manager.fingerprints[path] = fingerprint(path)
    end
  end
  record.holders[view] = { value = value }
  record.count = record.count + 1
  view.holds[record] = true
  return value
end

local function get(view, path, size)
  expectOpen(view)
  local leaf = view.manager.files[normalize(path, false)]
  assert(leaf, "asset not found: " .. path)
  if leaf.kind == "font" then
    assert(
      type(size) == "number" and size > 0 and size < math.huge,
      "font size must be positive and finite"
    )
    return acquire(view, leaf.path, leaf.kind, loaders[leaf.kind], pack(size))
  end
  assert(size == nil, "only fonts accept a size")
  return acquire(view, leaf.path, leaf.kind, loaders[leaf.kind], pack())
end

local function clearFields(view)
  for _, proxy in pairs(view.proxies) do
    for key in pairs(proxy.fields) do
      proxy.fields[key] = nil
    end
  end
end

local function closeView(view, errors)
  if view.closed then
    return
  end
  view.closed = true
  local manager = view.manager
  manager.views[view] = nil
  clearFields(view)
  for record in pairs(view.holds) do
    local holder = record.holders[view]
    record.holders[view] = nil
    record.count = record.count - 1
    local last = record.count == 0
    if last then
      local bucket = manager.records[record.id]
      bucket[record.key] = nil
      if next(bucket) == nil then
        manager.records[record.id] = nil
      end
      local path = record.path
      manager.pathRecords[path] = manager.pathRecords[path] - 1
      if manager.pathRecords[path] == 0 then
        manager.pathRecords[path], manager.fingerprints[path] = nil, nil
      end
    end
    if not record.shared then
      safelyRelease(errors, holder.value)
    end
    if last then
      safelyRelease(errors, record.base)
    end
  end
  view.holds = {}
  view.manager = nil
end

local function close(view)
  if view.closed then
    return
  end
  assert(not view.manager.reloading, "cannot close an asset owner during replacement")
  local errors = {}
  if view.rootOwner then
    local manager = view.manager
    manager.closing = true
    for owner in pairs(manager.views) do
      closeView(owner, errors)
    end
    managers[manager] = nil
  else
    closeView(view, errors)
  end
  if #errors > 0 then
    error(table.concat(errors, "\n"), 0)
  end
end

local function reload(manager, path)
  assert(not manager.reloading, "cannot recursively replace assets")
  manager.reloading = true
  local replacements = {}
  local ok, message = pcall(function()
    for _, bucket in pairs(manager.records) do
      for _, record in pairs(bucket) do
        if record.path == path then
          local replacement = { record = record, holders = {} }
          replacements[#replacements + 1] = replacement
          replacement.base = createBase(record)
          for owner in pairs(record.holders) do
            replacement.holders[owner] = { value = createHolder(record, replacement.base) }
          end
        end
      end
    end
  end)
  local errors = {}
  if not ok then
    for _, replacement in ipairs(replacements) do
      if not replacement.record.shared then
        for _, holder in pairs(replacement.holders) do
          safelyRelease(errors, holder.value)
        end
      end
      safelyRelease(errors, replacement.base)
    end
    manager.reloading = false
    return false, describe(message)
  end
  for _, replacement in ipairs(replacements) do
    local record = replacement.record
    if not record.shared then
      for _, holder in pairs(record.holders) do
        safelyRelease(errors, holder.value)
      end
    end
    safelyRelease(errors, record.base)
    record.base, record.holders = replacement.base, replacement.holders
  end
  if #replacements > 0 then
    manager.revision = manager.revision + 1
    for owner in pairs(manager.views) do
      clearFields(owner)
    end
  end
  manager.reloading = false
  if manager.dev and manager.pathRecords[path] then
    manager.fingerprints[path] = fingerprint(path)
  end
  if #errors > 0 then
    return true, table.concat(errors, "\n")
  end
  return true
end

-- Sort before sampling, so a limited sample is the same first records on
-- every call and does not jump around in the inspector.
local function inspect(manager, limit)
  local records = {}
  for _, bucket in pairs(manager.records) do
    for _, record in pairs(bucket) do
      records[#records + 1] = record
    end
  end
  table.sort(records, function(a, b)
    if a.path ~= b.path then
      return a.path < b.path
    end
    if a.kind ~= b.kind then
      return a.kind < b.kind
    end
    return a.serial < b.serial
  end)
  local rows = {}
  for index = 1, limit and math.min(#records, limit) or #records do
    local record = records[index]
    local ownerNames, parameters = {}, {}
    for owner in pairs(record.holders) do
      ownerNames[#ownerNames + 1] = owner.label
    end
    table.sort(ownerNames)
    if limit then
      for name = #ownerNames, 65, -1 do
        ownerNames[name] = nil
      end
    end
    for argument = 1, limit and math.min(record.args.n, 64) or record.args.n do
      parameters[argument] = tostring(record.args[argument])
    end
    rows[index] = {
      id = record.serial,
      path = record.path,
      kind = record.kind,
      owners = record.count,
      ownerNames = ownerNames,
      parameters = parameters,
      shared = record.shared,
    }
  end
  return rows
end

local function preload(view, name, items)
  assert(type(name) == "string" and type(items) == "table", "expected a named asset list")
  local entries = {}
  for index, item in ipairs(items) do
    local path = type(item) == "string" and item or item.path
    local size = type(item) == "table" and item.size or nil
    entries[index] = { path = normalize(path, false), size = size, status = "pending" }
  end
  return setmetatable({
    view = view,
    name = name,
    entries = entries,
    total = #entries,
    completed = 0,
    failed = 0,
    progress = #entries == 0 and 1 or 0,
    done = #entries == 0,
    cancelled = false,
    errors = {},
    slowestSeconds = 0,
    cursor = 1,
  }, Job)
end

function Job:cancel()
  if self.done then
    return
  end
  self.cancelled = true
  self.done = true
end

function Job:retry()
  expectOpen(self.view)
  assert(not self.updating, "cannot retry a preload job during its update")
  self.completed = 0
  for _, entry in ipairs(self.entries) do
    if entry.status == "loaded" then
      self.completed = self.completed + 1
    else
      entry.status = "pending"
    end
  end
  self.failed, self.errors, self.cursor = 0, {}, 1
  self.cancelled = false
  self.done = self.completed == self.total
  self.progress = self.total == 0 and 1 or self.completed / self.total
end

function Job:update(budget, maxItems)
  assert(not self.updating, "cannot update a preload job recursively")
  if self.done then
    return
  end
  if self.view.closed then
    self:cancel()
    return
  end
  assert(
    budget == nil or (type(budget) == "number" and budget >= 0 and budget < math.huge),
    "invalid preload budget"
  )
  assert(
    maxItems == nil
      or (
        type(maxItems) == "number"
        and maxItems > 0
        and maxItems < math.huge
        and maxItems % 1 == 0
      ),
    "invalid preload item limit"
  )
  local clock = love.timer and love.timer.getTime or os.clock
  local start = clock()
  local limit = maxItems or (budget and math.huge or 1)
  local processed = 0
  self.updating = true
  while self.cursor <= self.total and processed < limit do
    local entry = self.entries[self.cursor]
    self.cursor = self.cursor + 1
    if entry.status == "pending" then
      self.currentPath = entry.path
      local before = clock()
      local ok, message = pcall(get, self.view, entry.path, entry.size)
      local duration = clock() - before
      if self.slowestPath == nil or duration > self.slowestSeconds then
        self.slowestPath, self.slowestSeconds = entry.path, duration
      end
      entry.status = ok and "loaded" or "failed"
      if not ok then
        self.failed = self.failed + 1
        self.errors[#self.errors + 1] = { path = entry.path, message = describe(message) }
      end
      self.completed = self.completed + 1
      processed = processed + 1
      if self.view.closed then
        self:cancel()
      end
      if self.cancelled or (budget and clock() - start >= budget) then
        break
      end
    end
  end
  self.updating = false
  self.progress = self.completed / self.total
  self.done = self.cancelled or self.completed == self.total
  if self.done then
    self.currentPath = nil
  end
end

local newView
local function proxyFor(view, directory)
  local cached = view.proxies[directory]
  if cached then
    return cached.proxy
  end
  local fields = {}
  local proxy = setmetatable({}, {
    __index = function(_, key)
      if directory == view.root and view.methods[key] then
        return view.methods[key]
      end
      expectOpen(view)
      local value = fields[key]
      if value ~= nil then
        return value
      end
      local members = view.manager.directories[directory]
      local member = members and members[key]
      assert(member, "unknown asset: " .. tostring(key))
      if member.directory then
        value = proxyFor(view, member.directory)
      elseif member.kind == "font" then
        value = function(size)
          return get(view, relative(member.path, view.root), size)
        end
      else
        value = get(view, relative(member.path, view.root))
      end
      fields[key] = value
      return value
    end,
    __newindex = function()
      error("asset tables are read-only", 2)
    end,
  })
  view.proxies[directory] = { proxy = proxy, fields = fields }
  return proxy
end

newView = function(manager, rootOwner, label)
  manager.nextOwner = manager.nextOwner + 1
  local view = {
    manager = manager,
    root = manager.root,
    rootOwner = rootOwner,
    closed = false,
    holds = {},
    proxies = {},
    methods = {},
    label = label or (rootOwner and "Manager" or "Scope " .. manager.nextOwner),
  }
  manager.views[view] = true
  view.methods = {
    scope = function(_, owner, ownerLabel)
      expectOpen(view)
      assert(not owner:isClosed(), "cleanup scope is closed")
      assert(
        ownerLabel == nil or type(ownerLabel) == "string",
        "asset owner label must be a string"
      )
      local child = newView(view.manager, false, ownerLabel)
      local registered, message = pcall(owner.defer, owner, function()
        child:close()
      end)
      if not registered then
        child:close()
        error(message, 0)
      end
      return child
    end,
    close = function()
      close(view)
    end,
    isClosed = function()
      return view.closed
    end,
    get = function(_, path, size)
      return get(view, path, size)
    end,
    load = function(_, path, loader, ...)
      assert(type(loader) == "function", "expected a custom asset loader")
      return acquire(view, join(view.root, normalize(path, false)), "custom", loader, pack(...))
    end,
    preload = function(_, name, items)
      expectOpen(view)
      return preload(view, name, items)
    end,
    reload = function(_, path)
      expectOpen(view)
      return reload(view.manager, join(view.root, normalize(path, false)))
    end,
    inspect = function(_, limit)
      expectOpen(view)
      return inspect(view.manager, limit)
    end,
    revision = function()
      expectOpen(view)
      return view.manager.revision
    end,
  }
  return proxyFor(view, view.root)
end

function Assets.new(directory, options)
  local root = normalize(directory, true)
  local directories, files = scan(root)
  local manager = {
    root = root,
    directories = directories,
    files = files,
    records = {},
    views = {},
    loading = {},
    pathRecords = {},
    nextOwner = 0,
    nextRecord = 0,
    processors = options and options.processors or {},
    revision = 0,
    -- `tua dev` loads its hot-reload module before any game code. A signal
    -- file left in the output by an earlier dev session must not make an
    -- ordinary run read and hash every asset it loads.
    dev = package.loaded.tuahotreload ~= nil,
    fingerprints = {},
  }
  managers[manager] = true
  return newView(manager, true)
end

Assets.open = Assets.new

-- Called only by the development hot-reload shim after a successful rebuild.
function Assets._refreshAll()
  local errors = {}
  for manager in pairs(managers) do
    if manager.dev then
      local ok, directories, files = pcall(scan, manager.root)
      local keepTree = not ok
      if not ok then
        errors[#errors + 1] = describe(directories)
      end
      for path, previous in pairs(manager.fingerprints) do
        local current = fingerprint(path)
        if current ~= previous then
          local loaded, message = reload(manager, path)
          if loaded then
            manager.fingerprints[path] = current
          elseif current == false then
            -- A removed file may still have a usable live object. Retain its
            -- directory entry until the file can be loaded again.
            keepTree = true
          end
          if message then
            errors[#errors + 1] = path .. ": " .. message
          end
        end
      end
      if not keepTree then
        manager.directories, manager.files = directories, files
        for owner in pairs(manager.views) do
          clearFields(owner)
        end
      end
    end
  end
  if #errors > 0 then
    return false, table.concat(errors, "\n")
  end
  return true
end

return Assets
