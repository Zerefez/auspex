use super::com::{self, Base, Object, Out, Skipped, This};
use super::wide;
use std::ptr::{null, null_mut};
use windows_sys::core::{BSTR, GUID, HRESULT, PCWSTR};
use windows_sys::Win32::Foundation::{SysAllocString, SysFreeString, SysStringLen};
use windows_sys::Win32::System::Com::{
    CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows_sys::Win32::System::Variant::{VariantClear, VARIANT, VT_BSTR, VT_I4, VT_UI1};

const LOCATOR: GUID = GUID::from_u128(0x4590f811_1d3a_11d0_891f_00aa004b2e24);
const LOCATOR_INTERFACE: GUID = GUID::from_u128(0xdc12a687_737f_11cf_884d_00aa004b2e24);

#[repr(C)]
struct LocatorTable {
    base: Base,
    connect: unsafe extern "system" fn(This, BSTR, BSTR, BSTR, BSTR, i32, BSTR, This, Out) -> HRESULT,
}

#[repr(C)]
struct ServicesTable {
    base: Base,
    before_object: [Skipped; 3],
    object: unsafe extern "system" fn(This, BSTR, i32, This, Out, Out) -> HRESULT,
    before_query: [Skipped; 13],
    query: unsafe extern "system" fn(This, BSTR, BSTR, i32, This, Out) -> HRESULT,
    before_call: [Skipped; 3],
    call: unsafe extern "system" fn(This, BSTR, BSTR, i32, This, This, Out, Out) -> HRESULT,
}

#[repr(C)]
struct ListTable {
    base: Base,
    reset: Skipped,
    next: unsafe extern "system" fn(This, i32, u32, Out, *mut u32) -> HRESULT,
}

#[repr(C)]
struct RowTable {
    base: Base,
    qualifiers: Skipped,
    get: unsafe extern "system" fn(This, PCWSTR, i32, *mut VARIANT, *mut i32, *mut i32) -> HRESULT,
    put: unsafe extern "system" fn(This, PCWSTR, i32, *const VARIANT, i32) -> HRESULT,
    before_new: [Skipped; 9],
    new: unsafe extern "system" fn(This, i32, Out) -> HRESULT,
    before_method: [Skipped; 3],
    method: unsafe extern "system" fn(This, PCWSTR, i32, Out, Out) -> HRESULT,
}

pub struct Wmi(Object<ServicesTable>);

pub struct Row(Object<RowTable>);

struct Text(BSTR);

impl Text {
    fn new(text: &str) -> Self {
        Text(unsafe { SysAllocString(wide(text).as_ptr()) })
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        unsafe { SysFreeString(self.0) };
    }
}

struct Value(VARIANT);

impl Value {
    fn whole(number: i32) -> Self {
        let mut value = VARIANT::default();
        value.Anonymous.Anonymous.vt = VT_I4;
        value.Anonymous.Anonymous.Anonymous.lVal = number;
        Value(value)
    }

    fn number(&self) -> Option<u32> {
        let inner = unsafe { self.0.Anonymous.Anonymous };
        match inner.vt {
            VT_I4 => Some(unsafe { inner.Anonymous.lVal } as u32),
            VT_UI1 => Some(u32::from(unsafe { inner.Anonymous.bVal })),
            _ => None,
        }
    }

    fn text(&self) -> Option<String> {
        let inner = unsafe { self.0.Anonymous.Anonymous };
        if inner.vt != VT_BSTR {
            return None;
        }
        let start = unsafe { inner.Anonymous.bstrVal };
        if start.is_null() {
            return Some(String::new());
        }
        let text = unsafe { std::slice::from_raw_parts(start, SysStringLen(start) as usize) };
        Some(String::from_utf16_lossy(text))
    }
}

impl Drop for Value {
    fn drop(&mut self) {
        unsafe { VariantClear(&mut self.0) };
    }
}

impl Wmi {
    pub fn connect(namespace: &str) -> Option<Self> {
        const WINDOWS_LOGIN: u32 = 10;
        const NO_AUTHORIZATION: u32 = 0;
        com::use_on_this_thread();
        let locator: Object<LocatorTable> = unsafe { Object::create(&LOCATOR, &LOCATOR_INTERFACE)? };
        let place = Text::new(namespace);
        let services: Object<ServicesTable> = unsafe {
            Object::from(|out| {
                let connect = locator.table().connect;
                connect(locator.this(), place.0, null(), null(), null(), 0, null(), null_mut(), out)
            })?
        };
        let result = unsafe {
            CoSetProxyBlanket(
                services.this(),
                WINDOWS_LOGIN,
                NO_AUTHORIZATION,
                null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                null(),
                EOAC_NONE as u32,
            )
        };
        (result >= 0).then_some(Wmi(services))
    }

    pub fn rows(&self, query: &str) -> Vec<Row> {
        const FORWARD_ONLY_AND_AT_ONCE: i32 = 0x30;
        const PATIENCE_MS: i32 = 2000;
        let (language, query) = (Text::new("WQL"), Text::new(query));
        let list: Option<Object<ListTable>> = unsafe {
            Object::from(|out| {
                let ask = self.0.table().query;
                ask(self.0.this(), language.0, query.0, FORWARD_ONLY_AND_AT_ONCE, null_mut(), out)
            })
        };
        let Some(list) = list else { return Vec::new() };
        let next = || unsafe {
            let mut count = 0;
            Object::from(|out| (list.table().next)(list.this(), PATIENCE_MS, 1, out, &mut count)).map(Row)
        };
        std::iter::from_fn(next).collect()
    }

    pub fn call(&self, class: &str, path: &str, method: &str, input: (&str, u32)) -> Option<Row> {
        let (class, path, name) = (Text::new(class), Text::new(path), Text::new(method));
        let services = self.0.table();
        let class: Object<RowTable> =
            unsafe { Object::from(|out| (services.object)(self.0.this(), class.0, 0, null_mut(), out, null_mut()))? };
        let signature: Object<RowTable> = unsafe {
            Object::from(|out| (class.table().method)(class.this(), wide(method).as_ptr(), 0, out, null_mut()))?
        };
        let given: Object<RowTable> = unsafe { Object::from(|out| (signature.table().new)(signature.this(), 0, out))? };
        let value = Value::whole(input.1 as i32);
        let result = unsafe { (given.table().put)(given.this(), wide(input.0).as_ptr(), 0, &value.0, 0) };
        if result < 0 {
            return None;
        }
        let answer = unsafe {
            Object::from(|out| {
                (services.call)(self.0.this(), path.0, name.0, 0, null_mut(), given.this(), out, null_mut())
            })?
        };
        Some(Row(answer))
    }
}

impl Row {
    fn value(&self, name: &str) -> Option<Value> {
        let mut value = Value(VARIANT::default());
        let result = unsafe {
            (self.0.table().get)(self.0.this(), wide(name).as_ptr(), 0, &mut value.0, null_mut(), null_mut())
        };
        (result >= 0).then_some(value)
    }

    pub fn number(&self, name: &str) -> Option<u32> {
        self.value(name)?.number()
    }

    pub fn path(&self) -> Option<String> {
        self.value("__PATH")?.text()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Variant::VT_BOOL;

    #[test]
    fn rows_have_values() {
        let wmi = Wmi::connect(r"root\cimv2").unwrap();
        let rows = wmi.rows("SELECT * FROM Win32_Process WHERE ProcessId = 4");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].number("ProcessId"), Some(4));
        assert!(rows[0].path().unwrap().contains("Win32_Process"));
        assert!(wmi.rows("SELECT * FROM NoSuchClass").is_empty());
    }

    #[test]
    fn a_method_takes_a_number() {
        const LIST_FOLDER: u32 = 1;
        let wmi = Wmi::connect(r"root\cimv2").unwrap();
        let folder = wmi.rows(r"SELECT * FROM Win32_Directory WHERE Name = 'C:\\Windows'")[0].path().unwrap();
        let ask = |method, input| wmi.call("Win32_Directory", &folder, method, (input, LIST_FOLDER));
        let answer = ask("GetEffectivePermission", "Permissions").unwrap().value("ReturnValue").unwrap();
        let answer = unsafe { answer.0.Anonymous.Anonymous };
        assert_eq!((answer.vt, unsafe { answer.Anonymous.boolVal }), (VT_BOOL, -1));
        assert!(ask("GetEffectivePermission", "NoSuchInput").is_none());
        assert!(ask("NoSuchMethod", "Permissions").is_none());
    }
}
