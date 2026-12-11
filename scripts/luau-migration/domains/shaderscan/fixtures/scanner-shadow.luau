--!strict
return {
  on_compiled = function(name: number, path: number, replacement: number, previous: number)
    print(name + path + replacement + previous)
  end,
}
