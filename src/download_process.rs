use std::os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle};
use std::process::Child;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECTINFOCLASS,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows::Win32::System::Threading::TerminateProcess;

pub struct DownloadProcess {
    handle: OwnedHandle,
    is_job: bool,
    pub paused: bool,
}

impl DownloadProcess {
    pub fn attach(child: &Child) -> windows::core::Result<Self> {
        unsafe {
            let handle = CreateJobObjectW(None, None)?;
            let owned = OwnedHandle::from_raw_handle(handle.0);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            set_information(handle, JobObjectExtendedLimitInformation, &limits)?;
            AssignProcessToJobObject(handle, HANDLE(child.as_raw_handle()))?;
            Ok(Self {
                handle: owned,
                is_job: true,
                paused: false,
            })
        }
    }

    pub fn root_only(child: &Child) -> std::io::Result<Self> {
        Ok(Self {
            handle: child.as_handle().try_clone_to_owned()?,
            is_job: false,
            paused: false,
        })
    }

    pub fn can_pause(&self) -> bool {
        self.is_job
    }

    pub fn cancel(&self) -> windows::core::Result<()> {
        let handle = HANDLE(self.handle.as_raw_handle());
        unsafe {
            if self.is_job {
                TerminateJobObject(handle, 1)
            } else {
                TerminateProcess(handle, 1)
            }
        }
    }

    pub fn set_paused(&mut self, paused: bool) -> windows::core::Result<()> {
        // Windows job freezing also covers child processes such as FFmpeg.
        // The freeze information class is defined by the Windows native API.
        const FREEZE_INFORMATION: JOBOBJECTINFOCLASS = JOBOBJECTINFOCLASS(18);
        #[repr(C)]
        struct FreezeInformation {
            flags: u32,
            freeze: u8,
            swap: u8,
            reserved: [u8; 2],
            wake_filter: [u32; 2],
        }
        let info = FreezeInformation {
            flags: 1, // FreezeOperation
            freeze: u8::from(paused),
            swap: 0,
            reserved: [0; 2],
            wake_filter: [0; 2],
        };
        unsafe {
            set_information(
                HANDLE(self.handle.as_raw_handle()),
                FREEZE_INFORMATION,
                &info,
            )?
        };
        self.paused = paused;
        Ok(())
    }
}

unsafe fn set_information<T>(
    handle: HANDLE,
    class: JOBOBJECTINFOCLASS,
    info: &T,
) -> windows::core::Result<()> {
    SetInformationJobObject(
        handle,
        class,
        (info as *const T).cast(),
        std::mem::size_of::<T>() as u32,
    )
}
